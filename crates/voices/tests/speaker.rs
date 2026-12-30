//! The app's side against a stand-in for the helper (`stand-in/main.rs`), which also behaves badly.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use readaloud_core::speech::{Speaking, SpeechError, Stop};
use readaloud_voices::{
    EngineKind, Failure, Part, Patience, Program, SAMPLE_RATE, Speaker, Step, Voice, VoiceFile, VoiceSource,
    VoicesError,
};

/// Half a second.
const WORD: usize = SAMPLE_RATE as usize / 2;

struct Trial {
    speaker: Speaker,
    steps: Arc<Mutex<Vec<Step>>>,
    folder: PathBuf,
}

/// So much time that a busy computer does not matter, and so little that a test which waits for all of it
/// is soon over.
fn patience() -> Patience {
    let long = Duration::from_secs(30);
    Patience { greeting: long, cards: long, loading: long, preparing: long, sound: long, stopping: long }
}

/// A speaker whose helper has this wrong with it.
fn trial(wrong: &str, patience: Patience) -> Trial {
    static NUMBER: Mutex<u32> = Mutex::new(0);
    let number = {
        let mut number = NUMBER.lock().expect("no test holds it");
        *number += 1;
        *number
    };
    let folder = std::env::temp_dir().join(format!("readaloud-voices-{}-{number}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("there is a place for files");
    std::fs::write(folder.join("ming.gguf"), b"GGUF").expect("a file is written");
    let program = Program {
        helper: env!("CARGO_BIN_EXE_voices-stand-in").into(),
        library: wrong.into(),
        voices: folder.clone(),
        driver_cache: Some(folder.join("drivers")),
    };
    let steps = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&steps);
    let speaker = Speaker::new(program, patience, move |step| noted.lock().expect("it is free").push(step));
    Trial { speaker, steps, folder }
}

impl Drop for Trial {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).unwrap_or(());
    }
}

fn voice(id: &str, loud: f32) -> Voice {
    let from = VoiceSource::Recording { samples: vec![loud; 2400], words: "Good evening.".into() };
    Voice { id: id.into(), from }
}

fn ming() -> VoiceFile {
    VoiceFile { engine: EngineKind::Ming, file: "ming.gguf".into(), card: Some(3) }
}

impl Trial {
    fn open(&self) -> Result<(), VoicesError> {
        let voices = vec![voice("george", 0.25), voice("charlotte", 0.5)];
        self.speaker.open(ming(), voices, "george", &Stop::default())
    }

    fn opened(wrong: &str, patience: Patience) -> Self {
        let trial = trial(wrong, patience);
        trial.open().expect("it opens");
        trial
    }

    fn say(&self, text: &str) -> Result<Vec<Part>, VoicesError> {
        self.say_as(text, "george")
    }

    fn say_as(&self, text: &str, voice: &str) -> Result<Vec<Part>, VoicesError> {
        let mut reading = self.speaker.speak(text, voice)?;
        let mut parts = Vec::new();
        while let Some(part) = reading.next_part(&Stop::default())? {
            parts.push(part);
        }
        Ok(parts)
    }

    fn steps(&self) -> Vec<Step> {
        std::mem::take(&mut *self.steps.lock().expect("it is free"))
    }
}

fn samples(parts: &[Part]) -> usize {
    parts.iter().map(|part| part.samples.len()).sum()
}

#[test]
fn it_reads_a_text_and_says_which_piece_every_sound_belongs_to() {
    let trial = Trial::opened("well", patience());
    assert_eq!(trial.steps(), [Step::Loading, Step::Preparing]);
    let text = "One two three.\n\nFour  five.";
    let parts = trial.say(text).expect("it is said");
    assert_eq!(samples(&parts), 5 * WORD);
    let first: Vec<_> = parts.iter().filter(|part| part.text == (0..14)).cloned().collect();
    assert_eq!(samples(&first), 3 * WORD);
    assert!(first[0].begins && !first[0].ends && first.last().is_some_and(|part| part.ends));
    let second = &parts[first.len()..];
    assert_eq!(&text[second[0].text.clone()], "Four  five.");
    assert_eq!((second[0].begins, second[0].start), (true, 3 * WORD as u64));
    assert!(trial.steps().is_empty(), "nothing had to be got ready again");
}

#[test]
fn another_voice_is_got_ready_when_it_is_wanted_and_then_kept() {
    let trial = Trial::opened("well", patience());
    trial.steps();
    for (voice, loud, steps) in
        [("charlotte", 0.5, &[Step::Preparing][..]), ("george", 0.25, &[]), ("charlotte", 0.5, &[])]
    {
        let parts = trial.say_as("Hello.", voice).expect("it is said");
        assert!(parts.iter().flat_map(|part| &part.samples).all(|sample| *sample == loud), "{voice}");
        assert_eq!(trial.steps(), steps, "{voice}");
    }
    assert_eq!(trial.say_as("Hello.", "nobody"), Err(VoicesError::UnknownVoice("nobody".into())));
}

#[test]
fn a_piece_is_spoken_again_by_itself_in_another_way() {
    let trial = Trial::opened("well", patience());
    let text = "One two three.\n\nFour  five.";
    let parts = trial.say(text).expect("it is said");
    let piece = parts.last().expect("there are some").text.clone();
    for (take, loud) in [(0, 0.25), (1, 0.125), (2, 0.25 / 3.0)] {
        let mut reading = trial.speaker.speak_again(text, piece.clone(), "george", take).expect("it begins");
        assert_eq!(reading.pieces(), std::slice::from_ref(&piece));
        let mut again = Vec::new();
        while let Some(part) = reading.next_part(&Stop::default()).expect("it is said") {
            assert_eq!(part.text, piece);
            again.push(part);
        }
        assert_eq!(samples(&again), 2 * WORD, "nothing but this piece");
        assert!(again.iter().flat_map(|part| &part.samples).all(|sample| *sample == loud), "take {take}");
    }
    // The place of another text.
    let mut nothing = trial.speaker.speak_again("é", 1..90, "george", 1).expect("it begins");
    assert_eq!(nothing.next_part(&Stop::default()), Ok(None));
}

#[test]
fn a_voice_that_is_in_the_file_needs_no_recording() {
    let trial = trial("well", patience());
    let george = Voice { id: "george".into(), from: VoiceSource::BuiltIn("UK_George".into()) };
    trial.speaker.open(ming(), vec![george], "george", &Stop::default()).expect("it opens");
    let parts = trial.say("Hello.").expect("it is said");
    assert!(parts.iter().flat_map(|part| &part.samples).all(|sample| *sample == 0.75));
}

#[test]
fn it_tells_of_the_cards_before_anything_is_open() {
    let trial = trial("well", patience());
    let cards = trial.speaker.cards().expect("it knows");
    assert_eq!((cards[0].number, cards[0].memory_mb), (3, Some(8192)));
    assert_eq!(trial.say("Hello."), Err(VoicesError::NothingOpen));
}

#[test]
fn nothing_to_say_is_no_error_and_asks_nothing_of_the_helper() {
    let trial = Trial::opened("well", patience());
    assert_eq!(trial.say(" \n\n "), Ok(Vec::new()));
}

#[test]
fn it_stops_in_the_middle_at_once_and_the_next_reading_is_only_itself() {
    let trial = Trial::opened("well", patience());
    for _ in 0..3 {
        let mut reading = trial.speaker.speak(&"slowly ".repeat(40), "george").expect("it begins");
        reading.next_part(&Stop::default()).expect("it speaks").expect("there is something");
        let stop = Stop::default();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                stop.ask();
            });
            let mut parts = 0;
            let error = loop {
                match reading.next_part(&stop) {
                    Ok(Some(_)) => parts += 1,
                    other => break other,
                }
            };
            assert_eq!(error, Err(VoicesError::Stopped));
            assert!(parts < 100, "it went on for {parts} parts");
        });
        assert_eq!(reading.next_part(&Stop::default()), Ok(None), "after that there is nothing more");
        drop(reading);
        assert_eq!(samples(&trial.say("Hello there.").expect("it is said")), 2 * WORD);
    }
}

#[test]
fn a_reading_that_nobody_holds_any_more_is_left_off() {
    let trial = Trial::opened("well", patience());
    let mut reading = trial.speaker.speak(&"slowly ".repeat(4000), "george").expect("it begins");
    reading.next_part(&Stop::default()).expect("it speaks");
    drop(reading);
    drop(trial.speaker.speak("Not even begun.", "george").expect("it begins"));
    // All of it would take four hundred seconds.
    assert_eq!(samples(&trial.say("Hello.").expect("it is said")), WORD);
}

#[test]
fn when_the_helper_dies_that_is_an_error_once_and_it_is_started_again() {
    let trial = Trial::opened("dies", patience());
    trial.steps();
    let mut reading = trial.speaker.speak("One two three four.", "george").expect("it begins");
    let error = loop {
        match reading.next_part(&Stop::default()) {
            Ok(Some(_)) => {}
            Ok(None) => panic!("it was said to the end"),
            Err(error) => break error,
        }
    };
    drop(reading);
    let VoicesError::Died { printed, .. } = &error else { panic!("another error: {error}") };
    assert_eq!(printed, "a line before\nthe card has no more memory");
    assert!(trial.steps().is_empty());

    assert_eq!(samples(&trial.say("One two three four.").expect("it is said now")), 4 * WORD);
    assert_eq!(trial.steps(), [Step::Loading, Step::Preparing], "it was started again");
}

#[test]
fn what_cannot_be_said_is_an_error_and_the_helper_goes_on() {
    let trial = Trial::opened("well", patience());
    trial.steps();
    let failed = VoicesError::Failed { failure: Failure::Engine, reason: "it cannot be said".into() };
    assert_eq!(trial.say("This is unspeakable.\n\nAnd this is not."), Err(failed));
    assert_eq!(samples(&trial.say("Hello.").expect("it is said")), WORD);
    assert!(trial.steps().is_empty(), "nothing was started again");
}

#[test]
fn a_file_that_is_not_there_or_is_none_is_said_so() {
    let trial = trial("well", patience());
    std::fs::write(trial.folder.join("page.html"), b"<html>").expect("a file is written");
    for (file, wanted) in [("other.gguf", Failure::FileMissing), ("page.html", Failure::FileWrong)] {
        let file = VoiceFile { file: file.into(), ..ming() };
        let opened = trial.speaker.open(file, vec![voice("george", 0.25)], "george", &Stop::default());
        assert!(
            matches!(opened, Err(VoicesError::Failed { failure, .. }) if failure == wanted),
            "{opened:?}"
        );
        assert!(matches!(trial.say("Hello."), Err(VoicesError::Failed { .. })));
    }
    trial.open().expect("the right one opens after that");
    assert_eq!(samples(&trial.say("Hello.").expect("it is said")), WORD);
}

#[test]
fn a_helper_that_cannot_be_used_is_an_error_and_not_a_wait() {
    type IsIt = fn(&VoicesError) -> bool;
    let cases: [(&str, IsIt); 4] = [
        ("never-greets", |error| matches!(error, VoicesError::Silent { doing: "starting", .. })),
        ("ends-at-once", |error| {
            matches!(error, VoicesError::Died { printed, .. }
                    if printed.contains("libvulkan") && printed.contains("GGML_NO_BACKTRACE"))
        }),
        ("is-older", |error| matches!(error, VoicesError::OtherVersion(_))),
        ("is-another-program", |error| matches!(error, VoicesError::NotUnderstood(_))),
    ];
    for (wrong, is_it) in cases {
        let greeting = if wrong == "never-greets" { Duration::from_millis(300) } else { patience().greeting };
        let trial = trial(wrong, Patience { greeting, ..patience() });
        for _ in 0..2 {
            let error = trial.open().expect_err(wrong);
            assert!(is_it(&error), "{wrong}: {error}");
        }
    }
    // Nor is it left behind: it might not notice that the app has gone.
    let trial = trial("never-greets", Patience { greeting: Duration::from_millis(300), ..patience() });
    trial.open().expect_err("it never greets");
    std::thread::sleep(Duration::from_millis(200));
    std::fs::remove_file(trial.folder.join("alive")).expect("it was there");
    std::thread::sleep(Duration::from_millis(200));
    assert!(!trial.folder.join("alive").exists(), "it is still at it");

    let missing = Program {
        helper: "/there/is/no/helper".into(),
        library: "well".into(),
        voices: ".".into(),
        driver_cache: None,
    };
    let error = Speaker::new(missing, patience(), drop).cards().expect_err("there is nothing to start");
    assert!(matches!(error, VoicesError::NotStarted(_)), "{error}");
}

#[test]
fn a_helper_that_falls_silent_or_talks_nonsense_is_ended() {
    let short = Patience { sound: Duration::from_millis(500), ..patience() };
    let trial = Trial::opened("falls-silent", short);
    let begun = Instant::now();
    let error = trial.say("One two three four.").expect_err("it falls silent");
    assert!(matches!(error, VoicesError::Silent { doing: "speaking", .. }), "{error}");
    assert!(begun.elapsed() < Duration::from_secs(20));
    assert_eq!(samples(&trial.say("One two.").expect("a new one says this much")), 2 * WORD);

    let trial = Trial::opened("talks-nonsense", patience());
    let error = trial.say("One two three four.").expect_err("something else came");
    assert!(matches!(error, VoicesError::NotUnderstood(_)), "{error}");
    assert_eq!(samples(&trial.say("One two.").expect("a new one says this much")), 2 * WORD);
}

#[test]
fn a_helper_that_does_not_stop_is_replaced_without_a_word() {
    let trial = Trial::opened("deaf", Patience { stopping: Duration::from_millis(300), ..patience() });
    trial.steps();
    let mut reading = trial.speaker.speak("One two three four.", "george").expect("it begins");
    reading.next_part(&Stop::default()).expect("it speaks");
    drop(reading);
    let begun = Instant::now();
    assert_eq!(samples(&trial.say("Hello.").expect("it is said")), WORD);
    assert!(begun.elapsed() < Duration::from_secs(20));
    assert_eq!(trial.steps(), [Step::Loading, Step::Preparing], "by a new one");
}

#[test]
fn getting_ready_can_be_left_and_goes_on_meanwhile() {
    let trial = trial("slow", patience());
    let stop = Stop::default();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(150));
            stop.ask();
        });
        let opened = trial.speaker.open(ming(), vec![voice("george", 0.25)], "george", &stop);
        assert_eq!(opened, Err(VoicesError::Stopped));
    });
    assert_eq!(samples(&trial.say("Hello.").expect("it is said")), WORD);
    assert_eq!(trial.steps(), [Step::Loading, Step::Preparing], "each only once");
}

#[test]
fn what_it_prints_does_not_hold_it_up() {
    let trial = Trial::opened("prints", patience());
    assert_eq!(samples(&trial.say("One two three.").expect("it is said")), 3 * WORD);
}

#[test]
fn a_player_gets_it_in_pieces_and_is_told_which_is_the_last() {
    let trial = Trial::opened("well", patience());
    let stop = Stop::default();
    let mut reading = trial.speaker.speak("One two three. Four.", "george").expect("it begins");
    let first = reading.next(Duration::ZERO, &stop).expect("it speaks").expect("there is one");
    assert!((400..1000).contains(&first.utterance.duration_ms()), "{}", first.utterance.duration_ms());
    assert_eq!(first.utterance.sample_rate, SAMPLE_RATE);
    assert!(first.rest_ms.is_some_and(|rest| rest > 0));
    let rest = reading.next(Duration::MAX, &stop).expect("it speaks").expect("there is one");
    assert_eq!(rest.rest_ms, None);
    assert_eq!(first.utterance.samples.len() + rest.utterance.samples.len(), 4 * WORD);
    assert_eq!(reading.next(Duration::MAX, &stop).expect("that is no error"), None);
    drop(reading);

    // Also where there is nothing to say: whoever listens waits for an end.
    let mut nothing = trial.speaker.speak("", "george").expect("it begins");
    let piece = nothing.next(Duration::MAX, &stop).expect("it speaks").expect("there is one");
    assert!(piece.utterance.samples.is_empty() && piece.rest_ms.is_none());
    drop(nothing);

    stop.ask();
    let mut stopped = trial.speaker.speak("One.", "george").expect("it begins");
    assert!(matches!(stopped.next(Duration::MAX, &stop), Err(SpeechError::Stopped)));
}
