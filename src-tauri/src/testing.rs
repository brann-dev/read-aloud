//! A session to try things on: nothing is heard, nothing is downloaded, and everything it
//! writes is in a folder of its own that goes when the test ends.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use readaloud_core::levels::{Cost, Given, Level, Needs, News, OnNews, STANDARD};
use readaloud_core::models::Asset;
use readaloud_core::speech::{
    Lacks, OwnWords, Piece, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice, WordTiming,
    kokoro, speak_unless_stopped,
};
use readaloud_library::Chapter;
use readaloud_player::{Output, OutputError, Silent};
use readaloud_voices::levels::{self, Parts};

use crate::contract::{Event, Place, Playback, Tell};
use crate::opened;
use crate::phones::Phones;
use crate::quality::LookForCards;
use crate::session::{Places, Session};
use crate::shelf::LibraryPlace;

/// Only an app that is broken takes this long over anything.
const PATIENCE: Duration = Duration::from_secs(20);

/// "Speaks" a second for every letter, at normal speed.
#[derive(Default)]
pub struct Fake {
    /// What it calls itself, where that is not "fake".
    name: Option<&'static str>,
    /// While this is true it is still thinking, and answers nobody. It leaves off when it is told to.
    thinking: Mutex<bool>,
    answered: Arc<Condvar>,
    said: Mutex<Vec<String>>,
    /// Until it is told of others, nobody has any.
    own_words: Mutex<Arc<OwnWords>>,
    /// What it cannot speak without and does not have, as one that works on a graphics card may find.
    lacks: Mutex<Option<Lacks>>,
    news: Mutex<Option<OnNews>>,
}

impl Fake {
    pub fn called(name: &'static str) -> Self {
        Self { name: Some(name), ..Self::default() }
    }

    pub fn think(&self, on: bool) {
        *self.thinking.lock().unwrap() = on;
        self.answered.notify_all();
    }

    /// What it is opened with, as a level's opener is given it.
    pub fn heed(&self, given: &Given<'_>) {
        *self.own_words.lock().unwrap() = given.own_words.clone();
        *self.news.lock().unwrap() = Some(given.news.clone());
    }

    pub fn lack(&self, lacks: Option<Lacks>) {
        *self.lacks.lock().unwrap() = lacks;
    }

    fn tell(&self, one: News) {
        if let Some(news) = &*self.news.lock().unwrap() {
            news(one);
        }
    }

    fn try_to_speak(&self) -> Result<(), SpeechError> {
        let Some(lacks) = *self.lacks.lock().unwrap() else { return Ok(()) };
        let reason = "made to".to_string();
        self.tell(News::Unavailable { lacks, reason: reason.clone() });
        Err(SpeechError::Unavailable { lacks, reason })
    }

    /// Everything it was asked to say, since the start.
    pub fn said(&self) -> Vec<String> {
        self.said.lock().unwrap().clone()
    }
}

impl SpeechEngine for Fake {
    fn id(&self) -> &str {
        self.name.unwrap_or("fake")
    }
    fn sample_rate(&self) -> u32 {
        1000
    }
    fn voices(&self) -> &[Voice] {
        &[]
    }
    fn manner(&self, text: &str) -> String {
        self.own_words.lock().unwrap().manner(text)
    }
    fn get_ready(&self, _voice: &str, _stop: &Stop) -> Result<(), SpeechError> {
        self.tell(News::GettingReady { first: true });
        while *self.thinking.lock().unwrap() {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.try_to_speak()?;
        self.tell(News::Ready);
        Ok(())
    }
    fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        speak_unless_stopped(self, text, voice, speed, &Stop::default())
    }
    fn begin<'a>(
        &'a self,
        text: &str,
        _voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        Ok(Box::new(Sentence { fake: self, text: Some(text.to_string()), speed }))
    }
}

struct Sentence<'a> {
    fake: &'a Fake,
    text: Option<String>,
    speed: Speed,
}

impl Speaking for Sentence<'_> {
    fn next(&mut self, _patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        let Self { fake, speed, .. } = *self;
        let Some(text) = self.text.take() else { return Ok(None) };
        fake.try_to_speak()?;
        fake.said.lock().unwrap().push(text.clone());
        let answered = fake.answered.clone();
        stop.during(
            move || answered.notify_all(),
            || {
                let mut thinking = fake.thinking.lock().unwrap();
                while *thinking && !stop.is_asked() {
                    // Not for ever: it may be stopped just before it waits.
                    thinking = fake.answered.wait_timeout(thinking, Duration::from_millis(5)).unwrap().0;
                }
            },
        );
        if stop.is_asked() {
            return Err(SpeechError::Stopped);
        }
        let length = speed.shorten(u32::try_from(text.len()).unwrap() * 1000);
        let utterance = Utterance {
            samples: vec![0.1; length as usize],
            sample_rate: 1000,
            words: vec![WordTiming { text: 0..text.len(), start_ms: 0, end_ms: length }],
            skipped: Vec::new(),
        };
        Ok(Some(Piece { utterance, rest_ms: None }))
    }
}

/// Where nothing is that could speak on a graphics card.
pub fn no_program() -> Parts {
    Parts { helper: "there-is-no-such-program".into(), library: PathBuf::new(), drivers: None }
}

/// Those that the app has.
pub fn all_levels() -> Vec<Level> {
    levels::all(&no_program())
}

/// A level of voice quality with one file, which is nowhere to be had, and with Kokoro's voices.
pub fn level(id: &'static str, engine: &str, beside_standard: f64) -> Level {
    let asset = Asset {
        file: format!("{id}/voice.bin"),
        url: "http://127.0.0.1:9/voice.bin".to_string(),
        sha256: String::new(),
        bytes: 9,
    };
    Level {
        id,
        engine: engine.to_string(),
        assets: vec![asset],
        voices: kokoro::catalogue().collect(),
        tells_words: true,
        needs: Needs::Processor,
        cost: Cost { beside_standard, at_double: 1.0 },
        open: Arc::new(|_| Err(SpeechError::Model("there is nothing to open".to_string()))),
    }
}

/// Chapters without names and headings, as they are when they have been read in.
pub fn chapters(texts: &[&str]) -> Vec<Chapter> {
    let chapter = |text: &&str| Chapter {
        title: None,
        text: (*text).to_string(),
        headings: Vec::new(),
        estimated_ms: 0,
    };
    let mut chapters: Vec<Chapter> = texts.iter().map(chapter).collect();
    opened::estimate(&mut chapters);
    chapters
}

/// Gives out one file, on this computer: as many bytes of it as it is told to, and then no more
/// until it is told again.
pub struct Shop {
    pub address: String,
    gives: Arc<(Mutex<usize>, Condvar)>,
    /// The byte that each request asked to begin with.
    pub asked: Arc<Mutex<Vec<usize>>>,
}

impl Shop {
    pub fn open(file: &'static [u8]) -> Self {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", door.local_addr().unwrap());
        let gives = Arc::new((Mutex::new(file.len()), Condvar::new()));
        let asked = Arc::<Mutex<Vec<usize>>>::default();
        let (giving, noting) = (gives.clone(), asked.clone());
        std::thread::spawn(move || {
            for guest in door.incoming().flatten() {
                let (giving, noting) = (giving.clone(), noting.clone());
                std::thread::spawn(move || serve(guest, file, &giving, &noting));
            }
        });
        Self { address, gives, asked }
    }

    pub fn give(&self, bytes: usize) {
        *self.gives.0.lock().unwrap() = bytes;
        self.gives.1.notify_all();
    }
}

fn serve(guest: TcpStream, file: &[u8], gives: &(Mutex<usize>, Condvar), asked: &Mutex<Vec<usize>>) {
    let mut lines = BufReader::new(guest);
    let mut from = 0;
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some(range) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
            from = range.trim().trim_end_matches('-').parse().unwrap();
        }
    }
    asked.lock().unwrap().push(from);
    let mut guest = lines.into_inner();
    let status = if from == 0 { "200 OK" } else { "206 Partial Content" };
    let head =
        format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", file.len() - from);
    let _ = guest.write_all(head.as_bytes());
    for (at, byte) in file.iter().enumerate().skip(from) {
        drop(gives.1.wait_while(gives.0.lock().unwrap(), |gives| *gives <= at).unwrap());
        if guest.write_all(&[*byte]).is_err() {
            return;
        }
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
    stage_with(folder, vec![level(STANDARD, "fake", 1.0)])
}

/// A session with these levels of voice quality, on a computer without a graphics card.
pub fn stage_with(folder: &Folder, levels: Vec<Level>) -> Stage {
    stage_with_cards(folder, levels, Box::new(|| Ok(Vec::new())))
}

pub fn stage_with_cards(folder: &Folder, levels: Vec<Level>, cards: LookForCards) -> Stage {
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
        on_a_card: no_program(),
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
    let session = Session::start_with(places, levels, cards, tell.clone(), speakers).unwrap();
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
