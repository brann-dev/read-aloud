//! The app without its window: the voices on disk, the engine, the library, the document
//! that is read, the player. It tells whoever listens (the window) through a function, and
//! knows nothing of Tauri.

mod choosing;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use readaloud_core::kept::Kept;
use readaloud_core::levels::{Level, Needs, STANDARD};
use readaloud_core::models::{self, Go};
use readaloud_core::speech::{self, OwnWords, SpeechEngine, SpeechError, Speed, Stop};
use readaloud_core::turns::{First, Turns};
use readaloud_core::wav::Sound;
use readaloud_core::{text, wav};
use readaloud_library::{
    self as library, Arrival, Chapter, Contents, Device, DocumentId, Kind, LibraryError,
};
use readaloud_player::{Output, OutputError, Player, Report, Speakers, Status};
use readaloud_voices::cards;
use readaloud_voices::levels::{self, Parts};

use crate::contract::{
    Document, Entry, Event, Heard, Library, OwnWord, Place, Playback, Problem, ProblemKind, Reading,
    SavingPlan, Setup, SleepChoice, SleepTimer, Tell, Voice,
};
use crate::intake::Intake;
use crate::lock;
use crate::opened::{self, Opened};
use crate::quality::{LookForCards, Outside, Quality};
use crate::reading::Reader;
use crate::savings::{self, Savings, SpeechStore};
use crate::settings::Settings;
use crate::shelf::{LibraryPlace, Shelf};

/// For somebody who has nothing at hand to listen to. Its first line is its title.
const STORY: &str = include_str!("story.txt");
/// How often a download that stops by itself is started again before the person is asked.
pub const DOWNLOAD_TRIES: u32 = 3;
/// The window hears of the download's progress this often at most.
pub const PROGRESS_EVERY: Duration = Duration::from_millis(100);
/// How much speech is kept on disk, for phones and for saving: three hours at normal speed.
const SPEECH_BYTES: u64 = 512 * 1024 * 1024;

/// Where things are on this computer.
#[derive(Debug, Clone)]
pub struct Places {
    /// The folder the voices are downloaded into.
    pub voices: PathBuf,
    /// ONNX Runtime's library file, which comes with the app.
    pub runtime: PathBuf,
    /// The program that speaks on a graphics card, which comes with the app too.
    pub on_a_card: Parts,
    /// The folder of the voices' samples, which come with the app: a file `ID.wav` for each, and
    /// `LEVEL-ID.wav` for each in a better level.
    pub samples: PathBuf,
    /// The licences of what the app is made of, in the order to show them.
    pub licences: Vec<PathBuf>,
    pub settings: PathBuf,
    /// The folder where large files wait until they are read in.
    pub waiting: PathBuf,
    /// The folder that speech is kept in.
    pub speech: PathBuf,
    /// The file that is locked by the copy of the app that saves documents as files.
    pub saving: PathBuf,
    /// Where to save documents until a person has chosen a folder: the first of these that is
    /// there.
    pub music: Vec<PathBuf>,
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
    /// Has what is listened to spoken before what is saved.
    turns: Arc<Turns>,
    quality: Arc<Quality>,
    /// Held by whoever has another level speak: one at a time.
    switching: Mutex<()>,
    /// The computer is saying something to nobody, to find out how fast it is.
    trying: AtomicBool,
    speech: Arc<SpeechStore>,
    savings: Savings,
    /// The words that the person has said how to say. The library keeps them; whoever speaks, and
    /// whoever keeps speech, goes by these.
    own_words: Arc<OwnWords>,
    /// Held while they are changed, so that the last change is the one that counts.
    changing_words: Mutex<()>,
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

    /// Where the program is that speaks on a graphics card.
    pub fn on_a_card(&self) -> &Parts {
        &self.places.on_a_card
    }

    /// If the voices are on disk already, they are opened at once, on another thread.
    pub fn start(places: Places, tell: Tell) -> Result<Arc<Self>, LibraryError> {
        let speakers = || Speakers::open().map(|speakers| Box::new(speakers) as Box<dyn Output>);
        let (levels, parts) = (levels::all(&places.on_a_card), places.on_a_card.clone());
        Self::start_with(places, levels, Box::new(move || cards::look(&parts)), tell, speakers)
    }

    /// With something else than the computer's speakers to play through, other levels of voice quality, and
    /// other graphics cards.
    pub(crate) fn start_with(
        places: Places,
        levels: Vec<Level>,
        cards: LookForCards,
        tell: Tell,
        speakers: impl Fn() -> Result<Box<dyn Output>, OutputError> + Send + 'static,
    ) -> Result<Arc<Self>, LibraryError> {
        let settings = Settings::read(&places.settings);
        let shelf = Arc::new(Shelf::open(&places.library, tell.clone())?);
        let reader = Arc::new(Reader::new(tell.clone(), shelf.clone()));
        let sleep_timer = Arc::new(Mutex::new(SleepTimer::from(None)));
        let turns = Arc::new(Turns::default());
        let speech = Arc::new(SpeechStore::new(places.speech.clone(), SPEECH_BYTES));
        let own_words = Arc::new(OwnWords::default());
        // A library that cannot be read has said so already.
        own_words.set(spoken(shelf.look(|library| library.own_words()).unwrap_or_default()));
        let (news, heard) = channel();
        let quality = Arc::new(Quality::start(
            levels,
            (&settings.quality, settings.chosen_voices()),
            (places.voices.clone(), places.runtime.clone()),
            own_words.clone(),
            turns.clone(),
            tell.clone(),
            Outside { cards, news },
        ));
        let savings = Savings::start(savings::Parts {
            shelf: shelf.clone(),
            own_words: own_words.clone(),
            turns: turns.clone(),
            store: speech.clone(),
            tell: tell.clone(),
            quality: quality.clone(),
            claim: places.saving.clone(),
        });
        let hearing = reader.clone();
        let taking_turns = turns.clone();
        let suiting = quality.clone();
        let noting = sleep_timer.clone();
        let telling = tell.clone();
        let player =
            Player::start(
                speakers,
                quality.voice_in(quality.using()),
                move |report: Report<'_>| match report {
                    Report::Status(text, status) => {
                        taking_turns.awaited(matches!(status, Status::Preparing { .. }));
                        hearing.hear(text, status);
                        suiting.hear(status);
                    }
                    Report::Sample(voice) => telling(Event::Sample(voice.map(str::to_string))),
                    Report::Sleep(timer) => {
                        let timer = SleepTimer::from(timer);
                        *lock(&noting) = timer;
                        telling(Event::SleepTimer(timer));
                    }
                },
            );
        player.set_speed(settings.speed);

        let standard = quality.standard();
        let total_bytes = standard.bytes();
        let on_disk = standard.is_here(&places.voices);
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
            turns,
            quality,
            switching: Mutex::new(()),
            trying: AtomicBool::new(false),
            speech,
            savings,
            own_words,
            changing_words: Mutex::new(()),
        });
        let listening = Arc::downgrade(&session);
        // Without the thread, a set that cannot speak any more is an error in the player.
        let _ = std::thread::Builder::new().name("news".to_string()).spawn(move || {
            // Ends with the last who could tell something.
            for (level, news) in heard {
                let Some(session) = listening.upgrade() else { return };
                session.hear_news(level, news);
            }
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
        let standard = self.quality.standard();
        let (assets, total_bytes) = (&standard.assets, standard.bytes());
        let mut done_bytes = total_bytes
            - models::missing(assets, &self.places.voices).iter().map(|asset| asset.bytes).sum::<u64>();
        self.say_setup(Setup::Downloading { done_bytes, total_bytes });

        let mut told = Instant::now();
        let fetched = models::fetch_all(assets, &self.places.voices, DOWNLOAD_TRIES, &mut |done, total| {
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
                self.set_engine(engine.clone());
                self.say_setup(Setup::Ready);
                self.quality.say_again();
                self.get_ready(&*engine);
            }
            Err(error) => {
                let problem = self.quality.could_not_open(STANDARD, &error);
                self.say_setup(Setup::Failed { problem, done_bytes: total_bytes, total_bytes });
            }
        }
    }

    /// Puts the voices that need it on the graphics card, before somebody waits for them.
    fn get_ready(&self, engine: &dyn SpeechEngine) {
        let using = self.quality.using();
        if using.needs == Needs::Processor {
            return;
        }
        match engine.get_ready(&self.voice(), &Stop::default()) {
            // The first it has told by itself.
            Ok(()) | Err(SpeechError::Unavailable { .. }) => {}
            Err(error) => {
                let problem = self.quality.could_not_open(using.id, &error);
                self.stand_in(using.id, problem);
            }
        }
    }

    /// Those of the level that was chosen, or the standard ones when they cannot be opened.
    fn open_voices(&self) -> Result<Arc<dyn SpeechEngine>, SpeechError> {
        self.quality.look_for_standard();
        let chosen = self.quality.using().id;
        let opened = self.quality.engine(chosen);
        match opened {
            Err(error) if chosen != STANDARD => {
                self.quality.use_now(STANDARD);
                self.quality.could_not_open(chosen, &error);
                self.quality.engine(STANDARD)
            }
            opened => opened,
        }
    }

    /// What speaks from now on, in the voice that is chosen: the engine of the level in use.
    pub(crate) fn set_engine(&self, engine: Arc<dyn SpeechEngine>) {
        self.quality.adopt(&engine);
        let first: Arc<dyn SpeechEngine> = Arc::new(First::new(engine, self.turns.clone()));
        *lock(&self.engine) = Some(first.clone());
        self.player.set_engine(first, self.voice());
        self.savings.voices_are_ready();
    }

    /// What speaks, for whoever plays the sound elsewhere and wants some of it now. `None` until
    /// the voices are ready.
    pub fn engine_now(&self) -> Option<Arc<dyn SpeechEngine>> {
        self.turns.give_way();
        lock(&self.engine).clone()
    }

    /// For tests that put something into the library.
    #[cfg(test)]
    pub(crate) fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    /// For tests that make the computer faster or slower than it is.
    #[cfg(test)]
    pub(crate) fn turns(&self) -> &Turns {
        &self.turns
    }

    /// For the engines that tests make up.
    #[cfg(test)]
    pub(crate) fn words_as_spoken(&self) -> Arc<OwnWords> {
        self.own_words.clone()
    }

    /// For tests that ask what the window is not told.
    #[cfg(test)]
    pub(crate) fn quality_here(&self) -> &Quality {
        &self.quality
    }

    /// The speech that is kept on disk.
    pub fn kept(&self) -> Arc<Kept> {
        self.speech.get()
    }

    fn say_setup(&self, setup: Setup) {
        *lock(&self.setup) = setup.clone();
        (self.tell)(Event::Setup(setup));
    }

    /// In the order to offer them: those of the level that speaks. All of them are downloaded
    /// together, so they are known before they are there.
    pub fn voices(&self) -> Vec<Voice> {
        self.quality.using().voices.iter().map(Voice::from).collect()
    }

    /// The same of a voice of any level, whether or not that is in use.
    pub fn known_anywhere(&self, voice: &str) -> Result<(), Problem> {
        if self.quality.has_voice(voice) {
            Ok(())
        } else {
            Err(Problem::other(SpeechError::UnknownVoice(voice.to_string())))
        }
    }

    /// Whatever comes from a page is made part of a file's name only when it is a voice's id.
    pub fn known(&self, voice: &str) -> Result<(), Problem> {
        if self.has(voice) {
            Ok(())
        } else {
            Err(Problem::other(SpeechError::UnknownVoice(voice.to_string())))
        }
    }

    fn has(&self, voice: &str) -> bool {
        self.quality.using().voices.iter().any(|known| known.id == voice)
    }

    /// Plays the recording of a voice that comes with the app. What is being read pauses.
    pub fn sample(&self, voice: &str) -> Result<(), Problem> {
        self.known(voice)?;
        self.play_sample(voice, &self.sample_at(self.quality.using().id, voice))
    }

    /// `name` is what the window knows it by.
    fn play_sample(&self, name: &str, file: &Path) -> Result<(), Problem> {
        let sound = wav::read(file)
            .map_err(|error| Problem::other(format!("the sample at {}: {error}", file.display())))?;
        self.player.sample(name.to_string(), sound).map_err(|problem| (&problem).into())
    }

    fn sample_at(&self, level: &str, voice: &str) -> PathBuf {
        let name = if level == STANDARD { format!("{voice}.wav") } else { format!("{level}-{voice}.wav") };
        self.places.samples.join(name)
    }

    /// The same recording as the file it is, to be played elsewhere.
    pub fn sample_file(&self, voice: &str) -> Result<Vec<u8>, Problem> {
        self.known(voice)?;
        std::fs::read(self.sample_at(self.quality.using().id, voice)).map_err(Problem::other)
    }

    pub fn stop_sample(&self) {
        self.player.stop_sample();
    }

    /// The one that was chosen last in the level that speaks, or one like the last that was chosen
    /// elsewhere ([`levels::voice_for`]).
    pub fn voice(&self) -> String {
        self.quality.voice_in(self.quality.using())
    }

    /// The same for somebody who has chosen others, on a phone. One that is named here and is in no level is
    /// passed over.
    pub fn voice_like(&self, chosen: &[String]) -> String {
        let mut all = chosen.to_vec();
        all.extend(lock(&self.settings).chosen_voices());
        self.quality.voice_among(&all)
    }

    pub fn set_voice(&self, id: &str) -> Result<(), Problem> {
        self.known(id)?;
        let mut chosen = Vec::new();
        let saved = self.change_settings(|settings| {
            settings.choose_voice(id);
            chosen = settings.chosen_voices();
        });
        self.quality.chose(chosen);
        self.quality.asked();
        self.turns.give_way();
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
        self.quality.asked();
        self.turns.give_way();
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

    /// The words that the person has said how to say, by the alphabet.
    pub fn own_words(&self) -> Result<Vec<OwnWord>, Problem> {
        let shown = |own: library::OwnWord| OwnWord { word: own.word, said: own.said };
        let words = self.shelf.look(|library| library.own_words())?;
        Ok(words.into_iter().map(shown).collect())
    }

    /// Has a word said as `said` spells it, from now on and everywhere. `before` is what the same
    /// word was written like until now, when it is changed.
    pub fn set_own_word(&self, word: &str, said: &str, before: Option<&str>) -> Result<(), Problem> {
        let own = speech::OwnWord::new(word, said)?;
        let own = library::OwnWord { word: own.word, said: own.said };
        self.change_own_words(|library| library.note_own_word(&own, before))
    }

    pub fn forget_own_word(&self, word: &str) -> Result<(), Problem> {
        self.change_own_words(|library| library.forget_own_word(word))
    }

    fn change_own_words(
        &self,
        change: impl FnOnce(&mut library::Library) -> Result<(), LibraryError>,
    ) -> Result<(), Problem> {
        let _changing = lock(&self.changing_words);
        self.shelf.note(change).map_err(|error| Problem::from(&error))?;
        let before = OwnWords::default();
        before.set(self.own_words.list().to_vec());
        self.own_words.set(spoken(self.shelf.look(|library| library.own_words())?));
        let words = self.own_words()?;
        // Whatever is heard now or is ready to be heard, and has such a word in it.
        let now = self.own_words.clone();
        // If that has to be waited for, it is no sign of a computer that is too slow.
        self.quality.asked();
        self.player.say_anew(move |text| before.manner(text) != now.manner(text));
        self.savings.say_anew();
        (self.tell)(Event::OwnWords(words));
        Ok(())
    }

    /// What of these words decides how a text is said now.
    pub fn manner(&self, text: &str) -> String {
        self.own_words.manner(text)
    }

    /// Says something as it is spelled there, in the voice that is chosen: to hear whether it is
    /// right before it is kept. What is being read pauses, as for a voice's sample, and it is told
    /// as one, by what is said.
    pub fn hear_spelled(&self, said: &str) -> Result<(), Problem> {
        // The word itself is not what is tried here: any will do.
        let own = speech::OwnWord::new("word", said)?;
        let engine = self.engine_now().ok_or_else(|| Problem::other("the voices are not ready"))?;
        let spoken = engine.speak_spelled(&own.said, &self.voice()).map_err(|error| Problem::from(&error))?;
        if spoken.samples.is_empty() {
            return Err(speech::NotAWord::NoSpelling.into());
        }
        let sound = Sound { samples: spoken.samples, sample_rate: spoken.sample_rate };
        self.player.sample(said.to_string(), sound).map_err(|problem| (&problem).into())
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
        let mut chapters = vec![Chapter { title: None, text, headings, estimated_ms: 0 }];
        opened::estimate(&mut chapters);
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
        self.savings.leave(id);
        Ok(())
    }

    /// The documents that are being saved as files, and what can be done with them.
    pub fn savings(&self) -> &Savings {
        &self.savings
    }

    /// What saving a document as files would come to, in the folder and the voice of now.
    pub fn saving_plan(&self, id: DocumentId) -> Result<SavingPlan, Problem> {
        self.savings.plan(id, &self.save_folder(), &self.voice())
    }

    pub fn begin_saving(&self, id: DocumentId) -> Result<(), Problem> {
        self.savings.begin(id, &self.save_folder(), &self.voice())
    }

    /// Where the files are that the plan of now would make, or finds there.
    pub fn planned_path(&self, id: DocumentId) -> Result<PathBuf, Problem> {
        self.saving_plan(id).map(|plan| Path::new(&plan.folder.path).join(plan.name))
    }

    /// The folder that was chosen last, unless it is on a disk that is not there now.
    pub fn save_folder(&self) -> PathBuf {
        let chosen = lock(&self.settings).save_folder.clone();
        let all = || chosen.iter().chain(&self.places.music);
        all().find(|folder| folder.is_dir()).or_else(|| all().next()).cloned().unwrap_or_default()
    }

    pub fn set_save_folder(&self, folder: PathBuf) -> Result<(), Problem> {
        self.change_settings(|settings| settings.save_folder = Some(folder))
    }

    /// Makes this the document that is read. Whatever was playing stops.
    pub fn open(&self, id: DocumentId) -> Result<Document, Problem> {
        // First, since it may be this very document that is opened once more.
        self.reader.keep_place();
        let opened = self.opened(id)?;
        self.note_opened(&opened)?;
        self.reader.open(opened, &self.player).ok_or_else(|| no_chapter(id))
    }

    /// It is the first in the list now. A document that an older version of the app has read in has that
    /// one's guesses at its length beside it: they are made anew, so that the list says what the
    /// player says.
    fn note_opened(&self, opened: &Opened) -> Result<(), Problem> {
        self.shelf.change(|library| {
            library.note_lengths(opened.id, &opened.chapter_lengths())?;
            library.note_opened(opened.id)
        })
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
        self.note_opened(&opened)?;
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
        self.quality.asked();
        self.turns.give_way();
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
        self.savings.close();
    }
}

/// The words as the engine takes them.
fn spoken(words: Vec<library::OwnWord>) -> Vec<speech::OwnWord> {
    words.into_iter().map(|own| speech::OwnWord { word: own.word, said: own.said }).collect()
}

fn no_sentence(id: DocumentId, place: Place) -> Problem {
    Problem::other(format!("document {id} has no such sentence: {place:?}"))
}

pub fn no_chapter(id: DocumentId) -> Problem {
    Problem::other(format!("document {id} has no such chapter"))
}
