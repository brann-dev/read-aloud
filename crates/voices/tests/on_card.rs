//! The voices as the app has them, one sentence at a time, against the stand-in for the helper. It says two
//! sentences for real, and hums everything else, half a second for a word. In a hum no word is found, so
//! what is hummed is asked for three times.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use readaloud_core::levels::News;
use readaloud_core::speech::{
    Accent, Lacks, OwnWord, OwnWords, Speaker, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice,
    speak_among_unless_stopped,
};
use readaloud_voices::{EngineKind, Neighbours, OnCard, OneVoice, Program, Set, VoiceSource};

const HELLO: &str = "Hello, I'm George.";
const THIS: &str = "This is how I sound when I read to you.";
/// As the helper is given it: an engine that goes by the letters might say "red".
const AS_WRITTEN: &str = "This is how I sound when I reed to you.";
/// Only an engine that is broken takes this long over anything.
const PATIENCE: Duration = Duration::from_secs(20);
const NEVER: Duration = Duration::from_secs(3600);
const WAITS: Duration = Duration::from_millis(1500);

/// A folder for one test, removed at its end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let name =
            format!("readaloud-on-card-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::SeqCst));
        let folder = Self(std::env::temp_dir().join(name));
        std::fs::create_dir_all(&folder.0).expect("there is a place for files");
        folder
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap_or(());
    }
}

struct Trial {
    engine: Arc<OnCard>,
    own: Arc<OwnWords>,
    news: Arc<Mutex<Vec<News>>>,
    voices: PathBuf,
    _folder: Option<Folder>,
}

fn voice(id: &str) -> OneVoice {
    let voice = Voice {
        id: id.to_string(),
        name: id.to_string(),
        accent: Accent::British,
        origin: None,
        speaker: Speaker::Man,
    };
    OneVoice { voice, from: VoiceSource::BuiltIn(id.to_string()), gain: 0.0 }
}

fn trial(wrong: &str) -> Trial {
    let folder = Folder::new();
    let trial = trial_in(folder.0.join("ming"), wrong, NEVER, &Neighbours::default());
    Trial { _folder: Some(folder), ..trial }
}

fn trial_in(voices: PathBuf, wrong: &str, rest_after: Duration, neighbours: &Neighbours) -> Trial {
    std::fs::create_dir_all(&voices).expect("there is a place for files");
    std::fs::write(voices.join("ming.gguf"), b"GGUF").expect("a file is written");
    let set = Set {
        id: "ming".to_string(),
        engine: EngineKind::Ming,
        file: "ming.gguf".to_string(),
        memory_mb: 2_000,
        voices: vec![voice("george"), voice("emma")],
    };
    let program = Program {
        helper: env!("CARGO_BIN_EXE_voices-stand-in").into(),
        library: wrong.into(),
        voices: voices.clone(),
        driver_cache: Some(voices.join("drivers")),
    };
    let (own, news) = (Arc::<OwnWords>::default(), Arc::<Mutex<Vec<News>>>::default());
    let noted = news.clone();
    let on_news = Arc::new(move |one| noted.lock().unwrap().push(one));
    let engine = OnCard::new(set, program, own.clone(), on_news, neighbours, rest_after)
        .expect("the dictionaries are there");
    Trial { engine: Arc::new(engine), own, news, voices, _folder: None }
}

impl Trial {
    fn say_as(&self, text: &str, next: &[&str], voice: &str, speed: f64) -> Result<Utterance, SpeechError> {
        let speed = Speed::try_from(speed).unwrap();
        speak_among_unless_stopped(&*self.engine, text, next, voice, speed, &Stop::default())
    }

    fn say(&self, text: &str, next: &[&str]) -> Utterance {
        self.say_as(text, next, "george", 1.0).expect("it is said")
    }

    /// What the helper was asked for, one line each, with the take before it.
    fn asked(&self) -> Vec<String> {
        let said = std::fs::read_to_string(self.voices.join("said.txt")).unwrap_or_default();
        said.lines().map(str::to_string).collect()
    }

    fn news(&self) -> Vec<News> {
        std::mem::take(&mut self.news.lock().unwrap())
    }

    fn wait(&self, what: &str, there: impl Fn(&Self) -> bool) {
        let begun = Instant::now();
        while !there(self) {
            assert!(begun.elapsed() < PATIENCE, "waited for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn words<'a>(text: &'a str, utterance: &Utterance) -> Vec<&'a str> {
    utterance.words.iter().map(|word| &text[word.text.clone()]).collect()
}

/// The first and the last sample that is heard, in milliseconds.
fn heard(utterance: &Utterance) -> (usize, usize) {
    let is_loud = |sample: &f32| sample.abs() >= 0.01;
    let first = utterance.samples.iter().position(is_loud).expect("there is sound");
    let last = utterance.samples.iter().rposition(is_loud).expect("there is sound");
    (first / 24, last / 24)
}

#[test]
fn the_sentences_of_a_paragraph_are_said_in_one_go_and_each_is_had_by_itself() {
    let trial = trial("well");
    let hello = trial.say(HELLO, &[THIS]);
    let this = trial.say(THIS, &[]);
    assert_eq!(trial.asked(), [format!("0 {HELLO} {AS_WRITTEN}")]);
    let (alone, by_itself) =
        (trial.say_as(HELLO, &[], "emma", 1.0).unwrap(), trial.say_as(THIS, &[], "emma", 1.0).unwrap());
    assert_eq!(trial.asked().len(), 3, "another voice has to say it too");
    for (text, one, other) in [(HELLO, &hello, &alone), (THIS, &this, &by_itself)] {
        assert_eq!(words(text, one), words(text, other));
        assert!(one.duration_ms().abs_diff(other.duration_ms()) <= 30, "{text}");
        // The quiet around it is that of every engine.
        let (first, last) = heard(one);
        assert!(first.abs_diff(100) <= 2, "{text} begins after {first} ms");
        assert!((one.duration_ms() as usize - last).abs_diff(300) <= 2, "{text} ends at {last}");
        for (word, same) in one.words.iter().zip(&other.words) {
            assert!(word.start_ms.abs_diff(same.start_ms) <= 60, "{:?} and {:?}", word, same);
        }
    }
}

#[test]
fn a_jump_begins_with_the_sentence_that_was_jumped_to_and_what_was_said_is_there_for_another_speed() {
    let trial = trial("well");
    let after = trial.say(THIS, &[HELLO, HELLO]);
    assert_eq!(trial.asked(), [format!("0 {AS_WRITTEN} {HELLO} {HELLO}")]);
    let twice = trial.say_as(THIS, &[HELLO], "george", 2.0).unwrap();
    assert_eq!(trial.asked().len(), 1, "it is there already");
    assert!(twice.duration_ms().abs_diff(after.duration_ms() / 2) <= 15);
    assert!(twice.words[3].start_ms.abs_diff(after.words[3].start_ms / 2) <= 20);
    // Of the same words said twice the next is the one after the last.
    trial.say(HELLO, &[HELLO]);
    trial.say(HELLO, &[]);
    assert_eq!(trial.asked().len(), 1);
}

#[test]
fn no_more_is_said_in_one_go_than_the_engine_reads_well() {
    let trial = trial("well");
    trial.say(HELLO, &[THIS, THIS, HELLO, THIS, HELLO]);
    let first = format!("0 {HELLO} {AS_WRITTEN} {AS_WRITTEN} {HELLO}");
    assert_eq!(trial.asked(), [first], "the next one would be over 130 letters");
    // What nothing is said in takes no part, and is no sound by itself.
    trial.say_as(HELLO, &["* * *", THIS], "emma", 1.0).unwrap();
    assert_eq!(trial.asked()[1], format!("0 {HELLO} {AS_WRITTEN}"));
    assert!(trial.say("* * *", &[HELLO]).samples.is_empty());
    assert_eq!(trial.asked().len(), 2);
}

#[test]
fn numbers_and_the_persons_own_words_are_in_words() {
    let trial = trial("well");
    trial.own.set(vec![OwnWord::new("Nguyen", "win").unwrap()]);
    trial.say("Nguyen has 183 of them.", &[]);
    assert_eq!(trial.asked()[0], "0 win has one hundred eighty three of them.");
    let before = trial.asked().len();
    assert!(!trial.engine.manner("Nguyen has 183 of them.").is_empty());
    trial.own.set(Vec::new());
    trial.say("Nguyen has 183 of them.", &[]);
    assert!(trial.asked().len() > before, "it is said otherwise now");
    trial.engine.speak_spelled("nih-KOHL", "george").unwrap();
    assert_eq!(trial.asked().last().map(String::as_str), Some("0 nihkohl"));
}

#[test]
fn somebody_who_waits_hears_the_beginning_before_the_rest_is_made() {
    let trial = trial("held");
    let mut speaking = trial.engine.begin_among(THIS, &[HELLO], "george", Speed::NORMAL).unwrap();
    let first = speaking.next(WAITS, &Stop::default()).unwrap().expect("there is a beginning");
    assert!(first.rest_ms.is_some_and(|rest| rest > 0));
    assert!(!first.utterance.words.is_empty() && first.utterance.duration_ms() >= 900);
    std::fs::write(trial.voices.join("go-on"), "").unwrap();
    let mut whole = first.utterance;
    while let Some(piece) = speaking.next(WAITS, &Stop::default()).unwrap() {
        whole.append(piece.utterance);
    }
    drop(speaking);
    assert_eq!(words(THIS, &whole), THIS.trim_end_matches('.').split(' ').collect::<Vec<_>>());
    let again = trial.say(THIS, &[HELLO]);
    assert!(again.duration_ms().abs_diff(whole.duration_ms()) <= 5, "nothing is said twice or left out");
    assert_eq!(trial.asked().len(), 1);
}

#[test]
fn whoever_stops_leaves_off_at_once_and_what_nobody_wants_is_not_made() {
    let trial = trial("held");
    let stop = Arc::new(Stop::default());
    let (engine, asked) = (trial.engine.clone(), stop.clone());
    let saying = std::thread::spawn(move || {
        speak_among_unless_stopped(&*engine, THIS, &[HELLO], "george", Speed::NORMAL, &asked)
    });
    trial.wait("the helper to be at it", |trial| !trial.asked().is_empty());
    assert!(!trial.engine.is_at_rest());
    stop.ask();
    assert!(matches!(saying.join().unwrap(), Err(SpeechError::Stopped)));
    trial.wait("it to be left off", |trial| trial.engine.is_at_rest());
    assert_eq!(trial.news(), [News::GettingReady { first: true }, News::Ready]);
}

#[test]
fn of_two_who_listen_each_has_the_whole_of_a_sentence() {
    let trial = trial("takes-its-time");
    let say = |text: &'static str, next: &'static [&'static str], voice: &'static str| {
        let engine = trial.engine.clone();
        std::thread::spawn(move || {
            speak_among_unless_stopped(&*engine, text, next, voice, Speed::NORMAL, &Stop::default())
        })
    };
    let one = say(HELLO, &[THIS], "george");
    trial.wait("the first to be begun", |trial| trial.asked().len() == 1);
    let other = say(HELLO, &[], "emma");
    let one = one.join().unwrap().expect("it is not taken from whoever is at it");
    assert_eq!(words(HELLO, &one).len(), 3);
    assert_eq!(words(HELLO, &other.join().unwrap().unwrap()).len(), 3);
    // What came after the first was left off, and is said when it is asked for.
    trial.say(THIS, &[]);
    assert_eq!(trial.asked().len(), 3);
}

#[test]
fn when_the_helper_dies_in_a_sentence_it_is_said_again_and_nobody_notices() {
    let trial = trial("dies");
    let hello = trial.say(HELLO, &[THIS]);
    assert_eq!(words(HELLO, &hello).len(), 3);
    assert_eq!(trial.asked().len(), 2);
    let ready = |first| [News::GettingReady { first }, News::Ready];
    assert_eq!(trial.news(), [ready(true), ready(false)].concat());
}

#[test]
fn a_sentence_with_words_left_out_is_said_again_if_nobody_has_heard_it() {
    let whole = trial("well").say(THIS, &[]);
    let trial = trial("skips");
    let hello = trial.say(HELLO, &[THIS]);
    assert_eq!(words(HELLO, &hello).len(), 3);
    let this = trial.say(THIS, &[HELLO]);
    assert!(this.duration_ms().abs_diff(whole.duration_ms()) <= 30, "{} ms", this.duration_ms());
    let again = format!("1 {AS_WRITTEN} {HELLO}");
    assert_eq!(trial.asked(), [format!("0 {HELLO} {AS_WRITTEN}"), again]);
    // What was said well is had from there from now on.
    trial.say(THIS, &[]);
    trial.say(HELLO, &[]);
    assert_eq!(trial.asked().len(), 2);
}

#[test]
fn of_a_long_sentence_only_the_piece_that_lacks_words_is_said_again() {
    // Too long to be said in one go: it is cut after the first three.
    let text = [THIS, THIS, THIS, HELLO, THIS].join(" ");
    let whole = trial("well").say(&text, &[]);
    let trial = trial("skips");
    let mended = trial.say(&text, &[]);
    assert!(mended.duration_ms().abs_diff(whole.duration_ms()) <= 30, "{} ms", mended.duration_ms());
    assert_eq!(words(&text, &mended), words(&text, &whole));
    // It skips in what begins with "Hello" alone.
    let asked = trial.asked();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(asked[2].starts_with("1 Hello") && asked[1][1..] == asked[2][1..], "{asked:?}");
}

#[test]
fn one_that_never_has_all_of_its_words_is_taken_as_it_is_after_the_third_time() {
    let trial = trial("always-skips");
    let text = format!("{HELLO} {THIS}");
    let said = trial.say(&text, &[]);
    assert_eq!(words(&text, &said).len(), 13);
    let takes: Vec<String> = trial.asked().iter().map(|line| line[..1].to_string()).collect();
    assert_eq!(takes, ["0", "1", "2"]);
}

#[test]
fn what_cannot_speak_says_what_is_lacking_and_is_asked_again_later() {
    for (wrong, lacks) in [
        ("no-card", Lacks::Card),
        ("busy-card", Lacks::CardMemory),
        ("always-dies", Lacks::Program),
        ("ends-at-once", Lacks::Program),
    ] {
        let trial = trial(wrong);
        for _ in 0..2 {
            let said = trial.say_as(HELLO, &[THIS], "george", 1.0);
            assert!(
                matches!(&said, Err(SpeechError::Unavailable { lacks: found, .. }) if *found == lacks),
                "{wrong}: {said:?}"
            );
            let news = trial.news();
            assert!(
                matches!(news.last(), Some(News::Unavailable { lacks: found, .. }) if *found == lacks),
                "{wrong}: {news:?}"
            );
        }
        assert!(trial.engine.is_at_rest());
    }
}

#[test]
fn a_voice_file_that_is_none_is_named() {
    let trial = trial("well");
    std::fs::write(trial.voices.join("ming.gguf"), b"nothing of the sort").unwrap();
    let ready = trial.engine.get_ready("george", &Stop::default());
    assert!(matches!(ready, Err(SpeechError::ModelFile { path, .. }) if path.ends_with("ming.gguf")));
    assert_eq!(trial.news(), [News::GettingReady { first: true }, News::Ready], "it is not the card's fault");
}

#[test]
fn the_card_is_given_back_when_nothing_is_said_for_a_while() {
    let folder = Folder::new();
    let trial = trial_in(folder.0.join("ming"), "well", Duration::from_millis(300), &Neighbours::default());
    trial.engine.get_ready("george", &Stop::default()).unwrap();
    assert!(trial.engine.is_on_the_card());
    trial.wait("it to be given back", |trial| !trial.engine.is_on_the_card());
    trial.news();
    let hello = trial.say(HELLO, &[]);
    assert_eq!(words(HELLO, &hello).len(), 3);
    assert_eq!(trial.news(), [News::GettingReady { first: false }, News::Ready]);
}

#[test]
fn of_two_sets_that_have_no_room_together_the_other_one_leaves() {
    let folder = Folder::new();
    let both = Neighbours::default();
    let one = trial_in(folder.0.join("ming"), "room-for-one", NEVER, &both);
    one.say(HELLO, &[]);
    let other = trial_in(folder.0.join("qwen"), "room-for-one", NEVER, &both);
    other.say(HELLO, &[]);
    assert!(other.engine.is_on_the_card() && !one.engine.is_on_the_card());
    one.say(THIS, &[]);
    assert!(one.engine.is_on_the_card() && !other.engine.is_on_the_card());
}

#[test]
fn its_pace_is_that_of_the_work_and_not_of_the_waiting() {
    let trial = trial("takes-its-time");
    assert_eq!(trial.engine.pace().and_then(|pace| pace.share()), None);
    let text = [HELLO, THIS, HELLO, THIS].join(" ");
    let (mut waited, mut heard_ms) = (Duration::ZERO, 0);
    for voice in ["george", "emma"] {
        let begun = Instant::now();
        let said = trial.say_as(&text, &[], voice, 1.0).unwrap();
        waited += begun.elapsed();
        heard_ms += u64::from(said.duration_ms());
        // It is there already, and that tells nothing.
        let before = trial.engine.pace();
        trial.say_as(&text, &[], voice, 2.0).unwrap();
        assert_eq!(trial.engine.pace(), before);
    }
    let share = trial.engine.pace().and_then(|pace| pace.share()).expect("enough was said");
    // The stand-in rests for a fifth of the time, and for longer on a computer that is busy: a build machine
    // took all of the time over it. It is never more than was waited, which has the getting ready in it too.
    let waited = waited.as_secs_f64() * 1000.0 / heard_ms as f64;
    assert!(
        share >= 0.15 && share <= waited * 1.15,
        "a fifth of the time, or what it took: {share} of {waited}"
    );
}
