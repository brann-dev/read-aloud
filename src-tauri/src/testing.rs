//! A session to try things on: nothing is heard, nothing is downloaded, and everything it
//! writes is in a folder of its own that goes when the test ends.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use readaloud_core::speech::{SpeechEngine, SpeechError, Speed, Utterance, Voice, WordTiming};
use readaloud_player::{Output, OutputError, Silent};

use crate::contract::{Event, Place, Playback, Tell};
use crate::phones::Phones;
use crate::session::{Places, Session};
use crate::shelf::LibraryPlace;

/// Only an app that is broken takes this long over anything.
const PATIENCE: Duration = Duration::from_secs(20);

/// "Speaks" a second for every letter, at normal speed.
#[derive(Default)]
pub struct Fake {
    /// While this is true it is still thinking, and answers nobody.
    thinking: Mutex<bool>,
    answered: Condvar,
    said: Mutex<Vec<String>>,
}

impl Fake {
    pub fn think(&self, on: bool) {
        *self.thinking.lock().unwrap() = on;
        self.answered.notify_all();
    }

    /// Everything it was asked to say, since the start.
    pub fn said(&self) -> Vec<String> {
        self.said.lock().unwrap().clone()
    }
}

impl SpeechEngine for Fake {
    fn id(&self) -> &str {
        "fake"
    }
    fn sample_rate(&self) -> u32 {
        1000
    }
    fn voices(&self) -> &[Voice] {
        &[]
    }
    fn speak(&self, text: &str, _voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        self.said.lock().unwrap().push(text.to_string());
        drop(self.answered.wait_while(self.thinking.lock().unwrap(), |thinking| *thinking).unwrap());
        let length = speed.shorten(u32::try_from(text.len()).unwrap() * 1000);
        Ok(Utterance {
            samples: vec![0.1; length as usize],
            sample_rate: 1000,
            words: vec![WordTiming { text: 0..text.len(), start_ms: 0, end_ms: length }],
            skipped: Vec::new(),
        })
    }
}

/// Speakers that play nothing, and by a clock that stands still until the test moves it.
struct Hand {
    silent: Silent,
    given: Arc<AtomicUsize>,
}

impl Output for Hand {
    fn append(&mut self, samples: Vec<f32>, sample_rate: u32) {
        self.silent.append(samples, sample_rate);
        self.given.fetch_add(1, Ordering::SeqCst);
    }
    fn waiting(&mut self) -> usize {
        self.silent.waiting()
    }
    fn position(&mut self) -> Duration {
        self.silent.position()
    }
    fn pause(&mut self) {
        self.silent.pause();
    }
    fn resume(&mut self) {
        self.silent.resume();
    }
    fn set_volume(&mut self, volume: f32) {
        self.silent.set_volume(volume);
    }
    fn clear(&mut self) {
        self.silent.clear();
    }
    fn healthy(&self) -> bool {
        self.silent.healthy()
    }
}

/// A folder for one test, removed at its end.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("readaloud-session-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn library(&self) -> PathBuf {
        self.0.join("library.sqlite")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Stage {
    pub session: Arc<Session>,
    pub engine: Arc<Fake>,
    pub tell: Tell,
    events: Receiver<Event>,
    clock: Arc<Mutex<Instant>>,
    /// Sounds given to the speakers, since the start.
    given: Arc<AtomicUsize>,
    /// Who else is told of every event, as in the app.
    pub phones: Arc<OnceLock<Weak<Phones>>>,
}

/// A session on the folder's library, with voices.
pub fn stage(folder: &Folder) -> Stage {
    let stage = stage_without_voices(folder);
    stage.session.set_engine(stage.engine.clone());
    stage
}

pub fn stage_without_voices(folder: &Folder) -> Stage {
    let clock = Arc::new(Mutex::new(Instant::now()));
    let given = Arc::new(AtomicUsize::new(0));
    let speakers = {
        let (clock, given) = (clock.clone(), given.clone());
        move || -> Result<Box<dyn Output>, OutputError> {
            let clock = clock.clone();
            let silent = Silent::with_clock(1.0, Box::new(move || *clock.lock().unwrap()));
            Ok(Box::new(Hand { silent, given: given.clone() }))
        }
    };
    let (tell, events) = channel();
    let tell = Mutex::new(tell);
    let places = Places {
        voices: folder.path().join("voices"),
        runtime: folder.path().join("no-runtime"),
        samples: Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join("samples"),
        licences: vec![folder.path().join("licences.txt"), folder.path().join("more.txt")],
        settings: folder.path().join("settings.json"),
        waiting: folder.path().join("waiting"),
        speech: folder.path().join("speech"),
        saving: folder.path().join("saving.lock"),
        music: vec![folder.path().join("no-music"), folder.path().to_path_buf()],
        library: LibraryPlace::File(folder.library()),
    };
    let phones = Arc::new(OnceLock::<Weak<Phones>>::new());
    let listening = phones.clone();
    let tell = Arc::new(move |event| {
        if let Some(phones) = listening.get().and_then(Weak::upgrade) {
            phones.hear(&event);
        }
        drop(tell.lock().unwrap().send(event));
    });
    let session = Session::start_with(places, tell.clone(), speakers).unwrap();
    Stage { session, tell, engine: Arc::new(Fake::default()), events, clock, given, phones }
}

impl Stage {
    /// Every event up to and including the first that `wanted` accepts.
    pub fn until(&self, what: &str, wanted: impl Fn(&Event) -> bool) -> Vec<Event> {
        let deadline = Instant::now() + PATIENCE;
        let mut seen = Vec::new();
        loop {
            match self.events.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(event) => {
                    seen.push(event);
                    if wanted(seen.last().unwrap()) {
                        return seen;
                    }
                }
                Err(_) => panic!("waited for {what} and saw only {seen:?}"),
            }
        }
    }

    pub fn until_playing(&self, chapter: usize, sentence: usize) -> Vec<Event> {
        let place = Place { chapter, sentence };
        self.until(
            &format!("{place:?} to play"),
            |event| matches!(event, Event::Playback(Playback::Playing(spoken)) if spoken.place == place),
        )
    }

    /// Waits for something that no event tells of.
    pub fn wait(&self, what: &str, there: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !there(self) {
            assert!(Instant::now() < deadline, "waited for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Lets the sentence that is heard end, and no more than that, once `sounds` have been
    /// given to the speakers since the start: the one after it must be there too.
    pub fn end_sentence(&self, sounds: usize) {
        self.wait("the next sentence", |stage| stage.given() >= sounds);
        let Playback::Playing(heard) = self.session.playback() else { panic!("nothing plays") };
        self.forward(u64::from(heard.duration_ms - heard.position_ms));
    }

    /// Moves the time by which the sounds go.
    pub fn forward(&self, ms: u64) {
        *self.clock.lock().unwrap() += Duration::from_millis(ms);
    }

    /// How many sounds the speakers have been given.
    pub fn given(&self) -> usize {
        self.given.load(Ordering::SeqCst)
    }
}
