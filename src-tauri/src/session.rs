//! The app without its window: the voices on disk, the engine, the library, the document
//! that is read, the player. It tells whoever listens (the window) through a function, and
//! knows nothing of Tauri.

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use readaloud_core::models::{self, Go};
use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::kokoro::{self, Fallbacks, Kokoro, KokoroFiles};
use readaloud_core::speech::{SpeechEngine, SpeechError, Speed};
use readaloud_core::{text, wav};
use readaloud_library::{Arrival, Chapter, Contents, Device, DocumentId, Kind, LibraryError};
use readaloud_player::{Output, OutputError, Player, Report, Speakers};

use crate::contract::{
    Document, Entry, Event, Heard, Library, Place, Playback, Problem, ProblemKind, Reading, Setup,
    SleepChoice, SleepTimer, Tell, Voice,
};
use crate::intake::Intake;
use crate::lock;
use crate::opened::{self, Opened};
use crate::reading::Reader;
use crate::settings::Settings;
use crate::shelf::{LibraryPlace, Shelf};

/// For somebody who has nothing at hand to listen to. Its first line is its title.
const STORY: &str = include_str!("story.txt");
/// How often a download that stops by itself is started again before the person is asked.
const DOWNLOAD_TRIES: u32 = 3;
/// The window hears of the download's progress this often at most.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// Where things are on this computer.
#[derive(Debug, Clone)]
pub struct Places {
    /// The folder the voices are downloaded into.
    pub voices: PathBuf,
    /// ONNX Runtime's library file, which comes with the app.
    pub runtime: PathBuf,
    /// The folder of the voices' samples, which come with the app: a file `ID.wav` for each.
    pub samples: PathBuf,
    /// The licences of what the app is made of, in the order to show them.
    pub licences: Vec<PathBuf>,
    pub settings: PathBuf,
    /// The folder where large files wait until they are read in.
    pub waiting: PathBuf,
    pub library: LibraryPlace,
}

pub struct Session {
    places: Places,
    tell: Tell,
    setup: Mutex<Setup>,
    /// The download, or the opening of the voices, is running.
    setting_up: AtomicBool,
    settings: Mutex<Settings>,
    shelf: Arc<Shelf>,
    intake: Intake,
    /// The player's listener has it too.
    reader: Arc<Reader>,
    /// The player's last word on it. It is not kept for the next start.
    sleep_timer: Arc<Mutex<SleepTimer>>,
    player: Player,
    /// The voices, once they are ready. The player has them too.
    engine: Mutex<Option<Arc<dyn SpeechEngine>>>,
}

impl Session {
    /// The licences of everything the app is made of, one text after another.
    pub fn licences(&self) -> Result<String, Problem> {
        let mut whole = String::new();
        for file in &self.places.licences {
            let bytes = std::fs::read(file)
                .map_err(|error| Problem::other(format!("{}: {error}", file.display())))?;
            if !whole.is_empty() {
                whole.push_str("\n\n");
            }
            // Microsoft's has a few letters that are not UTF-8, and Windows' line ends.
            whole.push_str(&String::from_utf8_lossy(&bytes).replace('\r', ""));
        }
        Ok(whole)
    }

    /// If the voices are on disk already, they are opened at once, on another thread.
    pub fn start(places: Places, tell: Tell) -> Result<Arc<Self>, LibraryError> {
        let speakers = || Speakers::open().map(|speakers| Box::new(speakers) as Box<dyn Output>);
        Self::start_with(places, tell, speakers)
    }

    /// With something else than the computer's speakers to play through.
    pub(crate) fn start_with(
        places: Places,
        tell: Tell,
        speakers: impl Fn() -> Result<Box<dyn Output>, OutputError> + Send + 'static,
    ) -> Result<Arc<Self>, LibraryError> {
        let settings = Settings::read(&places.settings);
        let shelf = Arc::new(Shelf::open(&places.library, tell.clone())?);
        let reader = Arc::new(Reader::new(tell.clone(), shelf.clone()));
        let sleep_timer = Arc::new(Mutex::new(SleepTimer::from(None)));
        let hearing = reader.clone();
        let noting = sleep_timer.clone();
        let telling = tell.clone();
        let player =
            Player::start(speakers, settings.voice.clone(), move |report: Report<'_>| match report {
                Report::Status(text, status) => hearing.hear(text, status),
                Report::Sample(voice) => telling(Event::Sample(voice.map(str::to_string))),
                Report::Sleep(timer) => {
                    let timer = SleepTimer::from(timer);
                    *lock(&noting) = timer;
                    telling(Event::SleepTimer(timer));
                }
            });
        player.set_speed(settings.speed);

        let assets = models::kokoro();
        let total_bytes = assets.iter().map(|asset| asset.bytes).sum();
        let on_disk = models::missing(&assets, &places.voices).is_empty();
        // On disk they are only to be opened: a download with everything there, so that the
        // window never asks for a download that is not needed.
        let setup = if on_disk {
            Setup::Downloading { done_bytes: total_bytes, total_bytes }
        } else {
            Setup::Needed { total_bytes }
        };
        let intake = Intake::start(shelf.clone(), places.waiting.clone());
        let session = Arc::new(Self {
            places,
            tell,
            setup: Mutex::new(setup),
            setting_up: AtomicBool::new(false),
            settings: Mutex::new(settings),
            intake,
            shelf,
            reader,
            sleep_timer,
            player,
            engine: Mutex::new(None),
        });
        if on_disk {
            session.start_setup();
        }
        Ok(session)
    }

    pub fn setup(&self) -> Setup {
        lock(&self.setup).clone()
    }

    /// Starts the download, or carries it on. Does nothing while it runs or once it is done.
    pub fn start_setup(self: &Arc<Self>) {
        if self.setup() == Setup::Ready || self.setting_up.swap(true, Ordering::SeqCst) {
            return;
        }
        let session = self.clone();
        let started = std::thread::Builder::new().name("setup".to_string()).spawn(move || {
            session.set_up();
            session.setting_up.store(false, Ordering::SeqCst);
        });
        if let Err(error) = started {
            self.setting_up.store(false, Ordering::SeqCst);
            self.say_setup(Setup::Failed { problem: Problem::other(error), done_bytes: 0, total_bytes: 0 });
        }
    }

    fn set_up(&self) {
        let assets = models::kokoro();
        let total_bytes: u64 = assets.iter().map(|asset| asset.bytes).sum();
        let mut done_bytes = total_bytes
            - models::missing(&assets, &self.places.voices).iter().map(|asset| asset.bytes).sum::<u64>();
        self.say_setup(Setup::Downloading { done_bytes, total_bytes });

        let mut told = Instant::now();
        let fetched = models::fetch_all(&assets, &self.places.voices, DOWNLOAD_TRIES, &mut |done, total| {
            done_bytes = done;
            if told.elapsed() >= PROGRESS_EVERY || done == total {
                told = Instant::now();
                self.say_setup(Setup::Downloading { done_bytes: done, total_bytes: total });
            }
            Go::On
        });
        if let Err(error) = fetched {
            return self.say_setup(Setup::Failed { problem: (&error).into(), done_bytes, total_bytes });
        }

        match self.open_voices() {
            Ok(engine) => {
                self.set_engine(engine);
                self.say_setup(Setup::Ready);
            }
            Err(error) => {
                // A file of the right size that is not what it should be: without this it
                // would be found "already there" at every new try.
                let damaged = match &error {
                    SpeechError::ModelFile { path, .. } | SpeechError::VoiceFile { path, .. } => {
                        std::fs::remove_file(path).is_ok()
                    }
                    _ => false,
                };
                let kind = if damaged { ProblemKind::Damaged } else { ProblemKind::Other };
                let problem = Problem { kind, detail: error.to_string() };
                self.say_setup(Setup::Failed { problem, done_bytes: total_bytes, total_bytes });
            }
        }
    }

    fn open_voices(&self) -> Result<Arc<Kokoro>, SpeechError> {
        let runtime = OnnxRuntime::load(&self.places.runtime)?;
        let folder = self.places.voices.join(models::KOKORO_FOLDER);
        let files = KokoroFiles { model: folder.join(models::KOKORO_MODEL), voices: folder.join("voices") };
        Kokoro::load(&files, runtime, Fallbacks::guessing()?, Kokoro::sensible_threads()).map(Arc::new)
    }

    pub(crate) fn set_engine(&self, engine: Arc<dyn SpeechEngine>) {
        *lock(&self.engine) = Some(engine.clone());
        self.player.set_engine(engine);
    }

    /// What speaks, for whoever plays the sound elsewhere. `None` until the voices are ready.
    pub fn engine(&self) -> Option<Arc<dyn SpeechEngine>> {
        lock(&self.engine).clone()
    }

    fn say_setup(&self, setup: Setup) {
        *lock(&self.setup) = setup.clone();
        (self.tell)(Event::Setup(setup));
    }

    /// In the order to offer them. All of them are downloaded together, so they are known
    /// before they are there.
    pub fn voices(&self) -> Vec<Voice> {
        kokoro::catalogue().map(|voice| Voice::from(&voice)).collect()
    }

    /// Plays the recording of a voice that comes with the app. What is being read pauses.
    pub fn sample(&self, voice: &str) -> Result<(), Problem> {
        known(voice)?;
        let file = self.places.samples.join(format!("{voice}.wav"));
        let sound = wav::read(&file)
            .map_err(|error| Problem::other(format!("the sample at {}: {error}", file.display())))?;
        self.player.sample(voice.to_string(), sound).map_err(|problem| (&problem).into())
    }

    /// The same recording as the file it is, to be played elsewhere.
    pub fn sample_file(&self, voice: &str) -> Result<Vec<u8>, Problem> {
        known(voice)?;
        std::fs::read(self.places.samples.join(format!("{voice}.wav"))).map_err(Problem::other)
    }

    pub fn stop_sample(&self) {
        self.player.stop_sample();
    }

    pub fn voice(&self) -> String {
        lock(&self.settings).voice.clone()
    }

    pub fn set_voice(&self, id: &str) -> Result<(), Problem> {
        known(id)?;
        let saved = self.change_settings(|settings| settings.voice = id.to_string());
        self.player.set_voice(id.to_string());
        saved
    }

    pub fn speed(&self) -> Speed {
        lock(&self.settings).speed
    }

    /// `factor` is one of [`Speed::ALL`]; another is refused.
    pub fn set_speed(&self, factor: f64) -> Result<(), Problem> {
        let speed = Speed::try_from(factor).map_err(Problem::other)?;
        let saved = self.change_settings(|settings| settings.speed = speed);
        self.player.set_speed(speed);
        saved
    }

    /// The change is in use whether or not it could be saved: with an error, only the next
    /// start will have forgotten it.
    fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), Problem> {
        let mut settings = lock(&self.settings);
        change(&mut settings);
        settings.save(&self.places.settings).map_err(Problem::other)
    }

    pub fn library(&self) -> Result<Library, Problem> {
        self.shelf.list()
    }

    /// Adds a pasted text. Without a title it is called by its first line.
    pub fn add_text(&self, text: String, title: Option<&str>) -> Result<Entry, Problem> {
        self.add(Kind::Pasted, None, title, text, Vec::new())
    }

    /// Adds the short story that comes with the app.
    pub fn add_story(&self) -> Result<Entry, Problem> {
        self.add(Kind::Text, Some("Read Aloud"), None, STORY.to_string(), vec![0])
    }

    fn add(
        &self,
        kind: Kind,
        source: Option<&str>,
        title: Option<&str>,
        text: String,
        headings: Vec<usize>,
    ) -> Result<Entry, Problem> {
        if !text.chars().any(char::is_alphanumeric) {
            let detail = "there is no letter and no digit in the text".to_string();
            return Err(Problem { kind: ProblemKind::NoWords, detail });
        }
        let title = title.map(str::trim).filter(|title| !title.is_empty());
        let arrival = Arrival {
            title: title.map_or_else(|| text::title(&text), str::to_string),
            kind,
            source: source.map(str::to_string),
            origin: None,
        };
        let estimated_ms = opened::estimated_ms(&text);
        let chapters = vec![Chapter { title: None, text, headings, estimated_ms }];
        let contents = Contents { chapters, ..Contents::default() };
        self.shelf.change(|library| library.add(&arrival, &contents)).map(Entry::from)
    }

    /// Adds a file by its name and what is in it. It is in the list at once, and read in when
    /// those that were added before it have been.
    pub fn add_file(&self, name: &str, bytes: Vec<u8>) -> Result<Entry, Problem> {
        self.intake.file(name, bytes)
    }

    /// Adds the page behind a link, or the file it leads to, in the same way. One from this
    /// computer may lead to any other; one from a phone only to the public internet.
    pub fn add_link(&self, address: &str, device: Device) -> Result<Entry, Problem> {
        self.intake.link(address, device)
    }

    /// Tries a link that has failed once more.
    pub fn retry(&self, id: DocumentId, device: Device) -> Result<Entry, Problem> {
        self.intake.again(id, device)
    }

    /// A title of only white space changes nothing.
    pub fn rename(&self, id: DocumentId, title: &str) -> Result<(), Problem> {
        let title = title.trim();
        if title.is_empty() {
            return Ok(());
        }
        self.shelf.change(|library| library.rename(id, title))?;
        self.reader.rename(id, title);
        Ok(())
    }

    /// Takes a document out of the library. If it is the one that is read, that stops.
    pub fn remove(&self, id: DocumentId) -> Result<(), Problem> {
        self.shelf.change(|library| library.remove(id))?;
        self.reader.close(id, &self.player);
        Ok(())
    }

    /// Makes this the document that is read. Whatever was playing stops.
    pub fn open(&self, id: DocumentId) -> Result<Document, Problem> {
        // First, since it may be this very document that is opened once more.
        self.reader.keep_place();
        let document = self.shelf.look(|library| library.document(id))?;
        self.shelf.change(|library| library.note_opened(id))?;
        self.reader.open(document, &self.player).ok_or_else(|| no_chapter(id))
    }

    /// The document with the sentences of `chapter`, or of the one the listener is at.
    /// Nothing that is playing changes.
    pub fn view(&self, id: DocumentId, chapter: Option<usize>) -> Result<Document, Problem> {
        let opened = Opened::new(self.shelf.look(|library| library.document(id))?);
        opened.document(chapter, opened.start).ok_or_else(|| no_chapter(id))
    }

    /// The document to be read elsewhere, on from where the listener is. It is the first in the
    /// list then. Nothing that is read or open here changes.
    pub fn open_elsewhere(&self, id: DocumentId) -> Result<Opened, Problem> {
        let opened = self.opened(id)?;
        self.shelf.change(|library| library.note_opened(id))?;
        Ok(opened)
    }

    /// The document with its sentences.
    pub fn opened(&self, id: DocumentId) -> Result<Opened, Problem> {
        self.shelf.look(|library| library.document(id)).map(Opened::new)
    }

    /// Somebody who listens elsewhere has come to this place of `opened`, or to its end.
    pub fn heard_elsewhere(&self, opened: &Opened, place: Option<Place>) -> Result<(), Problem> {
        match place {
            None => self.shelf.finish(opened.id),
            Some(place) => {
                let kept = opened.kept_place(place).ok_or_else(|| no_sentence(opened.id, place))?;
                self.shelf.save_place(opened.id, &kept);
            }
        }
        self.reader.follow(Heard { id: opened.id, place });
        Ok(())
    }

    /// The document that is read, or would be on Play.
    pub fn reading(&self) -> Option<Reading> {
        self.reader.reading()
    }

    /// From `place`, or from where it was when none is given. A place the document does not
    /// have is not gone to.
    pub fn play(&self, place: Option<Place>) {
        match place {
            None => self.player.play(self.reader.moved()),
            Some(place) => {
                if let Some(sentence) = self.reader.number(place) {
                    self.player.play(Some(sentence));
                }
            }
        }
    }

    pub fn pause(&self) {
        self.player.pause();
    }

    pub fn playback(&self) -> Playback {
        self.reader.playback()
    }

    pub fn sleep_timer(&self) -> SleepTimer {
        *lock(&self.sleep_timer)
    }

    /// Has the reading pause by itself after so many minutes of listening or where the chapter
    /// ends. `choice` is one of [`SleepChoice::ALL`]; another is refused.
    pub fn set_sleep_timer(&self, choice: SleepChoice) -> Result<(), Problem> {
        if !SleepChoice::ALL.contains(&choice) {
            return Err(Problem::other(format!("the sleep timer cannot be set to {choice:?}")));
        }
        self.player.set_sleep(choice.sleep());
        Ok(())
    }

    /// To be called when the app closes. Every sentence that was begun is kept already; this
    /// is for one that was asked for and not heard yet.
    pub fn close(&self) {
        self.player.pause();
        self.reader.keep_place();
    }
}

/// Whatever comes from a page is made part of a file's name only when it is a voice's id.
pub fn known(voice: &str) -> Result<(), Problem> {
    if kokoro::catalogue().any(|known| known.id == voice) {
        Ok(())
    } else {
        Err(Problem::other(SpeechError::UnknownVoice(voice.to_string())))
    }
}

fn no_sentence(id: DocumentId, place: Place) -> Problem {
    Problem::other(format!("document {id} has no such sentence: {place:?}"))
}

pub fn no_chapter(id: DocumentId) -> Problem {
    Problem::other(format!("document {id} has no such chapter"))
}
