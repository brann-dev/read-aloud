use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use readaloud_core::speech::{Lacks, Piece, Speaking, SpeechError, Utterance, Voice, WordTiming};
use readaloud_library as library;

use super::*;
use crate::contract::ProblemKind;
use crate::savings::SpeechStore;
use crate::testing::Folder;

const LARGE: u64 = 100_000_000;
/// Only a program that is broken takes this long over anything.
const PATIENCE: Duration = Duration::from_secs(20);

/// Speaks a sentence in as many tenths of a second as it has letters, and notes what it was
/// asked to say. Held, it stays in the middle of a sentence, unless it is stopped.
#[derive(Default)]
struct Speaker {
    said: Mutex<Vec<String>>,
    held: Mutex<bool>,
    freed: Arc<Condvar>,
    /// A quarter faster than the app guesses, in place of a tenth of a second for a letter.
    quick: bool,
}

impl Speaker {
    fn hold(&self, on: bool) {
        *self.held.lock().unwrap() = on;
        self.freed.notify_all();
    }

    fn said(&self) -> Vec<String> {
        self.said.lock().unwrap().clone()
    }

    fn wait_for(&self, text: &str) {
        let deadline = Instant::now() + PATIENCE;
        while !self.said().iter().any(|said| said == text) {
            assert!(Instant::now() < deadline, "waited for {text:?} and heard {:?}", self.said());
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

impl SpeechEngine for Speaker {
    fn id(&self) -> &str {
        "speaker"
    }
    fn sample_rate(&self) -> u32 {
        1000
    }
    fn voices(&self) -> &[Voice] {
        &[]
    }
    fn begin<'a>(
        &'a self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        self.said.lock().unwrap().push(text.to_string());
        let (text, voice) = (text.to_string(), voice.to_string());
        Ok(Box::new(Saying { speaker: self, text: Some(text), voice, speed }))
    }
    fn speak(&self, text: &str, _voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        if text.starts_with("Fail") {
            return Err(SpeechError::Model("made to fail".to_string()));
        }
        assert!(!text.starts_with("Panic"), "made to");
        let length = match text.len() as u32 {
            _ if text.starts_with("Hush") => 0,
            letters if self.quick => speed.shorten(letters * 57 * 3 / 4),
            letters => speed.shorten(letters * 100),
        };
        Ok(Utterance {
            samples: vec![0.1; length as usize],
            sample_rate: 1000,
            words: vec![WordTiming { text: 0..text.len(), start_ms: 10, end_ms: length }],
            skipped: Vec::new(),
        })
    }
}

/// A sentence that is said when it is not held any more.
struct Saying<'a> {
    speaker: &'a Speaker,
    text: Option<String>,
    voice: String,
    speed: Speed,
}

impl Speaking for Saying<'_> {
    fn next(&mut self, _patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        let Some(text) = self.text.take() else { return Ok(None) };
        let freed = self.speaker.freed.clone();
        stop.during(
            move || freed.notify_all(),
            || {
                let mut held = self.speaker.held.lock().unwrap();
                while *held && !stop.is_asked() {
                    // Not for ever: it may be stopped just before it waits.
                    held = self.speaker.freed.wait_timeout(held, Duration::from_millis(5)).unwrap().0;
                }
            },
        );
        if stop.is_asked() {
            return Err(SpeechError::Stopped);
        }
        let utterance = self.speaker.speak(&text, &self.voice, self.speed)?;
        Ok(Some(Piece { utterance, rest_ms: None }))
    }
}

fn opened(id: library::DocumentId, chapters: &[&str]) -> Opened {
    let chapter = |text: &&str| library::Chapter {
        title: None,
        text: (*text).to_string(),
        headings: Vec::new(),
        estimated_ms: 0,
    };
    Opened::new(library::Document {
        id,
        title: "T".to_string(),
        chapters: chapters.iter().map(chapter).collect(),
        place: None,
    })
}

/// Paragraphs of one sentence, each long enough for a piece of its own.
fn long(paragraphs: std::ops::Range<usize>) -> String {
    paragraphs.map(|number| format!("{}.", sentence(number))).collect::<Vec<_>>().join("\n\n")
}

fn sentence(number: usize) -> String {
    format!("Sentence number {number} {}", "goes on and on ".repeat(20).trim_end())
}

fn speed(factor: f64) -> Speed {
    Speed::try_from(factor).unwrap()
}

fn list(chapters: &[&str]) -> List {
    List::new(&opened(1, chapters), "v", Speed::NORMAL, "salt", plainly)
}

/// No word is said as somebody wants it.
fn plainly(_: &str) -> String {
    String::new()
}

fn make(list: &List, at: usize) -> Made {
    list.make(at, &Speaker::default(), &Stop::default()).unwrap()
}

fn pieces(folder: &Folder, speaker: &Arc<Speaker>) -> Pieces {
    let speaker = speaker.clone();
    let voices = move || Some(speaker.clone() as Arc<dyn SpeechEngine>);
    Pieces::start(Box::new(voices), store(folder), Box::new(plainly), "salt".to_string())
}

fn store(folder: &Folder) -> Store {
    let store = SpeechStore::new(folder.path().join("speech"), LARGE);
    Box::new(move || store.get())
}

fn wait<T>(future: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async { tokio::time::timeout(PATIENCE, future).await.expect("it comes") })
}

/// Until nothing more is made ready for anybody.
fn settle(pieces: &Pieces) {
    let deadline = Instant::now() + PATIENCE;
    while pieces.shared.state.lock().unwrap().job().is_some() {
        assert!(Instant::now() < deadline, "it never has enough");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn only_the_pieces_in_which_a_word_is_said_otherwise_get_other_names() {
    let folder = Folder::new("pieces-manner");
    let manner = Arc::new(Mutex::new(String::new()));
    let now = manner.clone();
    let manner_of = move |text: &str| {
        if text.contains("Nguyen") { now.lock().unwrap().clone() } else { String::new() }
    };
    let speaker = Arc::new(Speaker::default());
    let voices = move || Some(speaker.clone() as Arc<dyn SpeechEngine>);
    let pieces = Pieces::start(Box::new(voices), store(&folder), Box::new(manner_of), "salt".to_string());
    let opened = opened(1, &["One.", "Mr. Nguyen spoke.", "Three."]);
    let names = || -> Vec<PieceId> {
        pieces.list(&opened, "v", Speed::NORMAL).into_iter().map(|piece| piece.id).collect()
    };
    let before = names();
    assert_eq!(names(), before);
    // The phone has heard the first two, and the computer knows them well.
    for id in &before[..2] {
        assert!(wait(pieces.piece(1, id)).unwrap().times.is_ok());
    }
    *manner.lock().unwrap() = "win".to_string();
    let after = names();
    assert_eq!((&after[0], &after[2]), (&before[0], &before[2]));
    assert_ne!(after[1], before[1]);
    // What the phone has not been told yet it still gets by the old name, and nothing fails.
    assert!(wait(pieces.piece(1, &before[1])).is_some());
    assert!(wait(pieces.piece(1, &after[1])).unwrap().times.is_ok());
    *manner.lock().unwrap() = String::new();
    assert_eq!(names(), before, "and back again");
}

/// The graphics card it works on was taken away.
struct Gone;

impl SpeechEngine for Gone {
    fn id(&self) -> &str {
        "gone"
    }
    fn sample_rate(&self) -> u32 {
        1000
    }
    fn voices(&self) -> &[Voice] {
        &[]
    }
    fn speak(&self, _: &str, _: &str, _: Speed) -> Result<Utterance, SpeechError> {
        Err(SpeechError::Unavailable { lacks: Lacks::Card, reason: "made to".to_string() })
    }
}

/// The page asks anew for everything when a piece fails, once. There has to be something to be had by then.
#[test]
fn a_phone_hears_that_an_engine_can_say_nothing_only_when_there_is_another_one() {
    let folder = Folder::new("pieces-gone");
    let other = Arc::new(AtomicBool::new(false));
    let (is_other, speaker) = (other.clone(), Arc::new(Speaker::default()));
    let voices = move || {
        let engine: Arc<dyn SpeechEngine> =
            if is_other.load(Ordering::SeqCst) { speaker.clone() } else { Arc::new(Gone) };
        Some(engine)
    };
    let pieces = Pieces::start(Box::new(voices), store(&folder), Box::new(plainly), "salt".to_string());
    let id = pieces.list(&opened(1, &["One. Two."]), "v", Speed::NORMAL)[0].id.clone();
    let changing = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        other.store(true, Ordering::SeqCst);
        Instant::now()
    });
    let made = wait(pieces.piece(1, &id)).unwrap();
    assert!(changing.join().unwrap() <= Instant::now());
    assert_eq!(made.times.as_ref().unwrap_err().kind, ProblemKind::NoCard);
    assert!(!made.sound.is_empty(), "a sound that is refused would be asked for over and over");
}

#[test]
fn a_document_is_cut_the_same_for_every_voice_and_speed_under_other_names() {
    let text = format!("Title\n\nShort. One.\n\n{}\n\nLast.", long(0..4));
    let opened = opened(1, &[&text, "Two.", &long(4..6)]);
    let mut names = HashMap::new();
    let first = List::new(&opened, "a", Speed::NORMAL, "salt", plainly).outlines();
    for voice in ["a", "b"] {
        for speed in Speed::ALL {
            let outlines = List::new(&opened, voice, speed, "salt", plainly).outlines();
            for (one, other) in first.iter().zip(&outlines) {
                assert_eq!(&Outline { id: other.id.clone(), ..one.clone() }, other);
                assert!(names.insert(other.id.clone(), ()).is_none());
            }
            assert_eq!(outlines.len(), first.len());
        }
    }
    let place = |outline: &Outline| (outline.chapter, outline.first, outline.count);
    assert_eq!(
        first.iter().map(place).collect::<Vec<_>>(),
        [(0, 0, 4), (0, 4, 1), (0, 5, 1), (0, 6, 2), (1, 0, 1), (2, 0, 1), (2, 1, 1)]
    );
    assert_eq!(first[0].paragraphs, [0, 1, 3], "the title, two sentences, and the first long one");
    assert_eq!(first[3].paragraphs, [6, 7]);
}

#[test]
fn the_times_of_sentences_and_words_are_those_in_the_sound() {
    // The accented letter is two bytes and one UTF-16 unit.
    let list = list(&["Caf\u{e9}. Ok then.\n\nHere.", "Next."]);
    let made = make(&list, 0);
    let times = made.times.as_ref().unwrap();
    let said: Vec<_> = times.sentences.iter().map(|said| (said.start_ms, said.duration_ms)).collect();
    // A tenth of a second for each byte, and the silence before the next sentence, paragraph, chapter.
    assert_eq!(said, [(0, 600 + 50), (650, 800 + 500), (1950, 500 + 1200)]);
    let words = &times.sentences[0].words;
    assert_eq!((words[0].start, words[0].end, words[0].start_ms, words[0].end_ms), (0, 5, 10, 600));
    assert_eq!(times.sentences[2].words[0].start_ms, 10, "from the start of its sentence");
    // Made up to a length with silence, since something comes after it.
    assert_eq!(times.duration_ms, 5500);
    assert_eq!(made.sound.len(), 44 + 2 * 5500, "every sample is in the file");
    assert_eq!(&made.sound[..4], b"RIFF");

    let from_second = make(&list, 0).sound_from(1);
    assert_eq!(from_second.len(), 44 + 2 * (5500 - 650), "it begins with the second sentence");
    assert_eq!(from_second[44..], made.sound[44 + 2 * 650..]);
    assert_eq!((made.sound_from(0), made.sound_from(9)), (made.sound.clone(), made.sound.clone()));

    let last = make(&list, 1).times.unwrap();
    assert_eq!(last.duration_ms, 500, "nothing comes after this one");
}

#[test]
fn faster_makes_the_silences_shorter_too() {
    let list = List::new(&opened(1, &["One.\n\nTwo."]), "v", speed(2.0), "salt", plainly);
    let times = make(&list, 0).times.unwrap();
    assert_eq!((times.sentences[1].start_ms, times.duration_ms), (200 + 250, 650));
}

#[test]
fn what_cannot_be_said_is_passed_over_and_a_piece_of_nothing_else_says_why() {
    let times = make(&list(&["One. Fail here. Hush. Two."]), 0).times.unwrap();
    let said: Vec<_> = times.sentences.iter().map(|said| (said.start_ms, said.duration_ms)).collect();
    assert_eq!(said, [(0, 450), (450, 0), (450, 0), (450, 400)]);

    let failed = make(&list(&["Fail here. Fail there."]), 0);
    assert!(failed.times.unwrap_err().detail.contains("made to fail"));
    assert!(failed.sound.len() > 1000, "a phone is given a silence to play, and no error");

    let nothing = make(&list(&["Hush."]), 0);
    assert_eq!(nothing.times.unwrap().duration_ms, 250, "and it ends");
}

#[test]
fn at_twice_the_speed_and_with_a_quick_voice_a_piece_is_still_longer_than_five_seconds() {
    let short = "It was late. The lamp was lit. Nobody came.".to_string();
    let chapters = [vec![short; 40].join("\n\n"), "Part Two".to_string(), long(0..3)];
    let opened = opened(1, &chapters.each_ref().map(String::as_str));
    let quick = Speaker { quick: true, ..Speaker::default() };
    for speed in Speed::ALL {
        let list = List::new(&opened, "v", speed, "salt", plainly);
        let count = list.outlines().len();
        assert!(count > 5);
        for at in 0..count - 1 {
            let length = list.make(at, &quick, &Stop::default()).unwrap().times.unwrap().duration_ms;
            assert!(length > 5000, "{length} ms at {speed}");
        }
    }
}

#[test]
fn a_piece_is_waited_for_and_the_next_ones_are_made_without_asking() {
    let folder = Folder::new("pieces-ahead");
    let speaker = Arc::new(Speaker::default());
    let pieces = pieces(&folder, &speaker);
    let outlines = pieces.list(&opened(1, &[&long(0..20)]), "v", Speed::NORMAL);
    assert_eq!(outlines.len(), 20);
    assert!(speaker.said().is_empty(), "nobody has asked for a sound");

    speaker.hold(true);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        let mut asked = std::pin::pin!(pieces.piece(1, &outlines[2].id));
        assert!(tokio::time::timeout(Duration::from_millis(50), asked.as_mut()).await.is_err(), "it is held");
        speaker.hold(false);
        let made = tokio::time::timeout(PATIENCE, asked).await.expect("it comes").expect("it is there");
        assert!(made.times.is_ok());
    });
    settle(&pieces);
    let expected: Vec<String> = (2..=2 + AHEAD).map(|number| format!("{}.", sentence(number))).collect();
    assert_eq!(speaker.said(), expected);
    assert!(wait(pieces.piece(1, "no such piece")).is_none());

    // Everything is there already, and one more comes after it.
    assert!(wait(pieces.piece(1, &outlines[3].id)).is_some());
    settle(&pieces);
    assert_eq!(speaker.said().len(), AHEAD + 2);
}

#[test]
fn whoever_waits_comes_before_what_is_made_ready_for_later() {
    let folder = Folder::new("pieces-turns");
    let speaker = Arc::new(Speaker::default());
    let pieces = pieces(&folder, &speaker);
    // Pieces of three sentences.
    let part = |number: usize| {
        let short = "and so on ".repeat(10);
        format!("First of {number} {short}. Second of {number} {short}. Third of {number} {short}.")
    };
    let text = (0..12).map(part).collect::<Vec<_>>().join("\n\n");
    let outlines = pieces.list(&opened(1, &[&text]), "v", Speed::NORMAL);
    assert_eq!((outlines.len(), outlines[0].count), (12, 3));
    assert!(wait(pieces.piece(1, &outlines[0].id)).is_some());
    speaker.wait_for(&first_of(1));
    settle(&pieces);

    // It is in the middle of piece 6 when somebody asks for piece 11.
    speaker.hold(true);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        assert!(pieces.piece(1, &outlines[1].id).await.is_some());
        speaker.wait_for(&first_of(6));
        let mut asked = std::pin::pin!(pieces.piece(1, &outlines[11].id));
        assert!(tokio::time::timeout(Duration::from_millis(20), asked.as_mut()).await.is_err());
        speaker.hold(false);
        assert!(tokio::time::timeout(PATIENCE, asked).await.expect("it comes").is_some());
    });
    let said = speaker.said();
    let at = said.iter().position(|said| *said == first_of(11)).unwrap();
    assert_eq!(said[at - 1], first_of(6), "no more of piece 6 was spoken first");
}

#[test]
fn a_sentence_that_nobody_waits_for_any_more_is_broken_off() {
    let folder = Folder::new("pieces-left");
    let speaker = Arc::new(Speaker::default());
    let pieces = pieces(&folder, &speaker);
    let outlines = pieces.list(&opened(1, &[&long(0..20)]), "v", Speed::NORMAL);
    // It is held all the time: nothing that is begun is ever said to its end.
    speaker.hold(true);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        for number in [0, 9, 4] {
            let mut asked = std::pin::pin!(pieces.piece(1, &outlines[number].id));
            assert!(tokio::time::timeout(Duration::from_millis(20), asked.as_mut()).await.is_err());
            speaker.wait_for(&format!("{}.", sentence(number)));
        }
    });
    let expected: Vec<String> = [0, 9, 4].map(|number| format!("{}.", sentence(number))).into();
    assert_eq!(speaker.said(), expected);
    // Nor does closing the app wait for it.
    drop(pieces);
}

fn first_of(number: usize) -> String {
    format!("First of {number} {}.", "and so on ".repeat(10))
}

#[test]
fn listening_a_second_time_costs_nothing_also_after_the_app_was_closed() {
    let folder = Folder::new("pieces-again");
    let speaker = Arc::new(Speaker::default());
    let text = long(0..3);
    let listen = || {
        let pieces = pieces(&folder, &speaker);
        let outlines = pieces.list(&opened(1, &[&text]), "v", Speed::NORMAL);
        let made = outlines.iter().map(|outline| wait(pieces.piece(1, &outline.id)).unwrap().sound.clone());
        made.collect::<Vec<_>>()
    };
    let first = listen();
    assert_eq!(speaker.said().len(), 3);
    assert_eq!(listen(), first);
    assert_eq!(speaker.said().len(), 3);
}

#[test]
fn nothing_is_made_until_there_are_voices_and_a_broken_piece_does_not_stop_the_rest() {
    let folder = Folder::new("pieces-voices");
    let engine: Arc<Mutex<Option<Arc<dyn SpeechEngine>>>> = Arc::default();
    let voices = engine.clone();
    let voices = Box::new(move || voices.lock().unwrap().clone());
    let pieces = Pieces::start(voices, store(&folder), Box::new(plainly), "salt".to_string());
    let text = format!("Panic{}\n\n{}", long(0..1), long(1..2));
    let outlines = pieces.list(&opened(1, &[&text]), "v", Speed::NORMAL);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        let mut asked = std::pin::pin!(pieces.piece(1, &outlines[0].id));
        assert!(tokio::time::timeout(Duration::from_millis(20), asked.as_mut()).await.is_err());
        *engine.lock().unwrap() = Some(Arc::new(Speaker::default()));
        let made = tokio::time::timeout(PATIENCE, asked).await.expect("it comes").unwrap();
        assert!(made.times.is_err());
    });
    assert!(wait(pieces.piece(1, &outlines[1].id)).unwrap().times.is_ok());
}

#[test]
fn a_phone_that_has_gone_is_not_worked_for() {
    let folder = Folder::new("pieces-gone");
    let speaker = Arc::new(Speaker::default());
    let pieces = pieces(&folder, &speaker);
    let outlines = pieces.list(&opened(1, &[&long(0..20)]), "v", Speed::NORMAL);
    speaker.hold(true);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        let asked = pieces.piece(1, &outlines[0].id);
        assert!(tokio::time::timeout(Duration::from_millis(20), asked).await.is_err());
    });
    speaker.wait_for(&format!("{}.", sentence(0)));
    pieces.leave(1);
    speaker.hold(false);
    settle(&pieces);
    drop(pieces);
    assert_eq!(speaker.said().len(), 1);
}
