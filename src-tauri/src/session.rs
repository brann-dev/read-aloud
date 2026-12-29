//! The app without its window: the voices on disk, the engine, the open text, the player.
//! It tells whoever listens (the window) through a function, and knows nothing of Tauri.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use readaloud_core::models::{self, Go};
use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::kokoro::{Fallbacks, Kokoro, KokoroFiles};
use readaloud_core::speech::{SpeechEngine, SpeechError};
use readaloud_core::text::{self, Passage};
use readaloud_player::{Line, Output, Player, Speakers, Status};

use crate::contract::{Document, Playback, Problem, ProblemKind, Sentence, Setup, Voice};
use crate::settings::Settings;

/// The silence between two paragraphs, on top of the 0.4 s between two sentences.
const PARAGRAPH_PAUSE_MS: u32 = 350;
/// How often a download that stops by itself is started again before the person is asked.
const DOWNLOAD_TRIES: u32 = 3;
/// The window hears of the download's progress this often at most.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// What the window is told without having asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Setup(Setup),
    Playback(Playback),
}

pub type Tell = Arc<dyn Fn(Event) + Send + Sync>;

/// Where things are on this computer.
#[derive(Debug, Clone)]
pub struct Places {
    /// The folder the voices are downloaded into.
    pub voices: PathBuf,
    /// ONNX Runtime's library file, which comes with the app.
    pub runtime: PathBuf,
    pub settings: PathBuf,
}

pub struct Session {
    places: Places,
    tell: Tell,
    setup: Mutex<Setup>,
    /// The download, or the opening of the voices, is running.
    setting_up: AtomicBool,
    engine: Mutex<Option<Arc<Kokoro>>>,
    settings: Mutex<Settings>,
    /// The sentences of the open text. The player's listener reads them too.
    texts: Arc<Mutex<Arc<[String]>>>,
    player: Player,
}

impl Session {
    /// If the voices are on disk already, they are opened at once, on another thread.
    pub fn start(places: Places, tell: Tell) -> Arc<Self> {
        let settings = Settings::read(&places.settings);
        let texts: Arc<Mutex<Arc<[String]>>> = Arc::new(Mutex::new(Arc::from([])));

        let listener = {
            let (tell, texts) = (tell.clone(), texts.clone());
            move |status: &Status| {
                let texts = lock(&texts).clone();
                tell(Event::Playback(Playback::from_status(status, &texts)));
            }
        };
        let open = || Speakers::open().map(|speakers| Box::new(speakers) as Box<dyn Output>);
        let player = Player::start(open, settings.voice.clone(), listener);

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
        let session = Arc::new(Self {
            places,
            tell,
            setup: Mutex::new(setup),
            setting_up: AtomicBool::new(false),
            engine: Mutex::new(None),
            settings: Mutex::new(settings),
            texts,
            player,
        });
        if on_disk {
            session.start_setup();
        }
        session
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
                *lock(&self.engine) = Some(engine.clone());
                self.player.set_engine(engine);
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

    fn say_setup(&self, setup: Setup) {
        *lock(&self.setup) = setup.clone();
        (self.tell)(Event::Setup(setup));
    }

    /// In the order to offer them. Empty until the voices are ready.
    pub fn voices(&self) -> Vec<Voice> {
        lock(&self.engine)
            .as_ref()
            .map_or_else(Vec::new, |engine| engine.voices().iter().map(Voice::from).collect())
    }

    pub fn voice(&self) -> String {
        lock(&self.settings).voice.clone()
    }

    pub fn set_voice(&self, id: &str) -> Result<(), Problem> {
        if let Some(engine) = lock(&self.engine).as_ref()
            && !engine.voices().iter().any(|voice| voice.id == id)
        {
            return Err(Problem::other(SpeechError::UnknownVoice(id.to_string())));
        }
        let saved = {
            let mut settings = lock(&self.settings);
            settings.voice = id.to_string();
            settings.save(&self.places.settings)
        };
        self.player.set_voice(id.to_string());
        // The voice is in use either way; only the next start would forget it.
        saved.map_err(Problem::other)
    }

    /// Makes this text the document. Whatever was playing stops.
    pub fn open(&self, text: String) -> Document {
        let passage = Passage::from_plain_text(text, "en");
        let sentences = passage.sentences();
        let lines: Vec<Line> = (sentences.iter().enumerate())
            .map(|(number, sentence)| {
                let ends_paragraph =
                    sentences.get(number + 1).is_some_and(|next| next.paragraph != sentence.paragraph);
                Line {
                    text: passage.sentence_text(sentence).to_string(),
                    pause_after_ms: if ends_paragraph { PARAGRAPH_PAUSE_MS } else { 0 },
                }
            })
            .collect();
        let document = Document {
            title: text::title(passage.text()),
            sentences: (sentences.iter().zip(&lines))
                .map(|(sentence, line)| Sentence {
                    text: line.text.clone(),
                    paragraph: sentence.paragraph,
                    estimated_ms: text::estimated_ms(&line.text) + line.pause_after_ms,
                })
                .collect(),
        };
        *lock(&self.texts) = lines.iter().map(|line| line.text.clone()).collect();
        self.player.load(lines);
        document
    }

    pub fn play(&self, sentence: Option<usize>) {
        self.player.play(sentence);
    }

    pub fn pause(&self) {
        self.player.pause();
    }

    pub fn playback(&self) -> Playback {
        let texts = lock(&self.texts).clone();
        Playback::from_status(&self.player.status(), &texts)
    }
}

/// A lock that another thread panicked while holding still holds what it held, and what
/// is kept in these is valid at every moment: carry on with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
