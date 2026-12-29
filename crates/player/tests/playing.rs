//! The player, heard through an output that plays nothing, twenty times faster than
//! speakers would, with an engine that "speaks" a second for every letter. A sentence of
//! two letters is then a tenth of a second here: long enough for the player to see it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use readaloud_core::speech::{SpeechEngine, SpeechError, Utterance, Voice, WordTiming};
use readaloud_player::{Line, Output, OutputError, Player, Problem, Silent, Status};

#[derive(Default)]
struct Fake {
    /// Every sentence it was asked for, with the voice.
    asked: Mutex<Vec<(String, String)>>,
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
    fn speak(&self, text: &str, voice: &str) -> Result<Utterance, SpeechError> {
        self.asked.lock().unwrap().push((text.to_string(), voice.to_string()));
        if text.starts_with("fail") {
            return Err(SpeechError::Model("it would not speak".to_string()));
        }
        let length = u32::try_from(text.len()).unwrap() * 1000;
        Ok(Utterance {
            samples: vec![0.1; length as usize],
            sample_rate: 1000,
            words: vec![WordTiming { text: 0..text.len(), start_ms: 0, end_ms: length }],
            skipped: Vec::new(),
        })
    }
}

struct Stage {
    player: Player,
    engine: Arc<Fake>,
    heard: Receiver<Status>,
    speakers_work: Arc<AtomicBool>,
    /// How often the speakers were opened.
    opened: Arc<AtomicUsize>,
}

const SPEED: f64 = 20.0;
const PATIENCE: Duration = Duration::from_secs(5);

fn stage(sentences: &[&str]) -> Stage {
    let (tell, heard) = channel();
    let speakers_work = Arc::new(AtomicBool::new(true));
    let work = speakers_work.clone();
    let opened = Arc::new(AtomicUsize::new(0));
    let count = opened.clone();
    let open = move || -> Result<Box<dyn Output>, OutputError> {
        if work.load(Ordering::SeqCst) {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Silent::new(SPEED)))
        } else {
            Err(OutputError::NoDevice("unplugged".to_string()))
        }
    };
    let player = Player::start(open, "first".to_string(), move |status: &Status| {
        let _ = tell.send(status.clone());
    });
    let engine = Arc::new(Fake::default());
    player.set_engine(engine.clone());
    player.load(sentences.iter().map(|text| Line { text: (*text).to_string(), pause_after_ms: 0 }).collect());
    Stage { player, engine, heard, speakers_work, opened }
}

impl Stage {
    /// Every status up to and including the first that `wanted` accepts.
    fn until(&self, what: &str, wanted: impl Fn(&Status) -> bool) -> Vec<Status> {
        let deadline = Instant::now() + PATIENCE;
        let mut seen = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.heard.recv_timeout(left) {
                Ok(status) => {
                    seen.push(status);
                    if wanted(seen.last().unwrap()) {
                        return seen;
                    }
                }
                Err(_) => panic!("waited for {what} and saw only {seen:?}"),
            }
        }
    }

    fn until_playing(&self, sentence: usize) -> Vec<Status> {
        self.until(
            &format!("sentence {sentence} to play"),
            |status| matches!(status, Status::Playing(spoken) if spoken.sentence == sentence),
        )
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.engine.asked.lock().unwrap().clone()
    }
}

fn played(statuses: &[Status]) -> Vec<usize> {
    statuses
        .iter()
        .filter_map(|status| match status {
            Status::Playing(spoken) => Some(spoken.sentence),
            _ => None,
        })
        .collect()
}

#[test]
fn every_sentence_is_played_in_order_and_then_it_is_finished() {
    let stage = stage(&["aa", "bbb", "cc", "dd"]);
    assert_eq!(stage.player.status(), Status::Idle);
    stage.player.play(None);
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [0, 1, 2, 3]);
    assert_eq!(seen.first(), Some(&Status::Preparing { sentence: 0 }), "it says it is getting ready first");
    assert_eq!(stage.player.status(), Status::Finished);
}

#[test]
fn a_playing_sentence_carries_its_length_and_its_words() {
    let stage = stage(&["abcd"]);
    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.duration_ms, 4000);
    assert_eq!(spoken.words, [WordTiming { text: 0..4, start_ms: 0, end_ms: 4000 }]);
    assert!(spoken.position_ms < 2000, "it has only just begun: {}", spoken.position_ms);
}

#[test]
fn the_silence_after_a_sentence_is_part_of_its_length() {
    let stage = stage(&[]);
    stage.player.load(vec![Line { text: "abcd".to_string(), pause_after_ms: 300 }]);
    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.duration_ms, 4300);
}

#[test]
fn pausing_keeps_the_place_and_playing_carries_on_from_it() {
    let long = "x".repeat(8); // eight seconds: 400 ms here
    let stage = stage(&[&long, "bb"]);
    stage.player.play(None);
    stage.until_playing(0);
    std::thread::sleep(Duration::from_millis(60));
    stage.player.pause();
    let seen = stage.until("the pause", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
    assert_eq!(paused.sentence, 0);
    assert!(paused.position_ms >= 800 && paused.position_ms < 8000, "paused at {} ms", paused.position_ms);

    std::thread::sleep(Duration::from_millis(300));
    assert!(matches!(stage.player.status(), Status::Paused(_)), "nothing moves while it is paused");

    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(resumed)) = seen.last() else { unreachable!() };
    assert!(resumed.position_ms >= paused.position_ms, "it carried on, it did not start again");
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [1]);
    assert_eq!(stage.asked().len(), 2, "nothing was spoken twice");
}

#[test]
fn pausing_before_anything_is_heard_is_a_pause_at_that_sentence() {
    let stage = stage(&["aa", "bb"]);
    // No engine can be this quick: the pause arrives in the same look as the play.
    stage.player.play(Some(1));
    stage.player.pause();
    let seen = stage.until("the pause", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
    assert_eq!((paused.sentence, paused.duration_ms), (1, 0));
    stage.player.play(None);
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [1]);
}

#[test]
fn it_jumps_to_the_sentence_that_was_asked_for() {
    let long = "x".repeat(8);
    let stage = stage(&[&long, &long, "cc", "dd"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.player.play(Some(2));
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [2, 3]);
    assert!(seen.contains(&Status::Preparing { sentence: 2 }));
}

#[test]
fn a_sentence_that_does_not_exist_is_not_jumped_to() {
    let stage = stage(&["aa"]);
    stage.player.play(Some(7));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stage.player.status(), Status::Idle);
}

#[test]
fn a_new_voice_says_the_sentence_being_heard_again() {
    let long = "x".repeat(8);
    let stage = stage(&["aa", &long, "cc"]);
    stage.player.play(None);
    stage.until_playing(1);
    stage.player.set_voice("second".to_string());
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [1, 2]);
    let asked = stage.asked();
    assert!(asked.contains(&(long.clone(), "first".to_string())));
    assert!(asked.contains(&(long, "second".to_string())));
    assert_eq!(asked.last(), Some(&("cc".to_string(), "second".to_string())));
}

#[test]
fn listening_again_after_the_end_starts_at_the_beginning() {
    let stage = stage(&["aa", "bb"]);
    stage.player.play(None);
    stage.until("the end", |status| *status == Status::Finished);
    stage.player.play(None);
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [0, 1]);
}

#[test]
fn a_new_text_stops_the_old_one() {
    let long = "x".repeat(8);
    let stage = stage(&[&long, &long]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.player.load(vec![Line { text: "new".to_string(), pause_after_ms: 0 }]);
    stage.until("it to stop", |status| *status == Status::Idle);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stage.player.status(), Status::Idle, "it does not start the new text by itself");
    stage.player.play(None);
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [0]);
    assert_eq!(stage.asked().last(), Some(&("new".to_string(), "first".to_string())));
}

#[test]
fn one_sentence_that_cannot_be_spoken_is_left_out() {
    let stage = stage(&["aa", "fail", "cc"]);
    stage.player.play(None);
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [0, 2]);
}

#[test]
fn three_in_a_row_that_cannot_be_spoken_stop_it_with_the_reason() {
    let stage = stage(&["aa", "fail 1", "fail 2", "fail 3", "ee"]);
    stage.player.play(None);
    let seen = stage.until("it to give up", |status| matches!(status, Status::Failed { .. }));
    assert_eq!(
        seen.last(),
        Some(&Status::Failed {
            sentence: 3,
            problem: Problem::Speech("the speech model failed: it would not speak".to_string())
        }),
    );
}

#[test]
fn no_speakers_is_said_and_it_plays_once_they_are_back() {
    let stage = stage(&["aa", "bb"]);
    stage.speakers_work.store(false, Ordering::SeqCst);
    stage.player.play(None);
    let seen = stage.until("the failure", |status| matches!(status, Status::Failed { .. }));
    assert!(
        matches!(seen.last(), Some(Status::Failed { sentence: 0, problem: Problem::NoSpeakers(_) })),
        "{seen:?}"
    );

    stage.speakers_work.store(true, Ordering::SeqCst);
    stage.player.play(None);
    let seen = stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [0, 1]);
}

#[test]
fn the_speakers_are_given_back_after_the_end_and_taken_again_to_listen_again() {
    let stage = stage(&["aa", "bb"]);
    stage.player.rest_after(Duration::from_millis(50));
    stage.player.play(None);
    stage.until("the end", |status| *status == Status::Finished);
    assert_eq!(stage.opened.load(Ordering::SeqCst), 1);

    std::thread::sleep(Duration::from_millis(200));
    stage.player.play(None);
    let seen = stage.until("the end again", |status| *status == Status::Finished);
    assert_eq!(played(&seen), [0, 1]);
    assert_eq!(stage.opened.load(Ordering::SeqCst), 2);
}

#[test]
fn after_a_long_pause_the_sentence_starts_again() {
    // Long enough that a slow computer is still in it when the pause comes.
    let long = "b".repeat(60);
    let stage = stage(&["aa", &long, "cc"]);
    stage.player.rest_after(Duration::from_millis(50));
    stage.player.play(Some(1));
    stage.until(
        "the second sentence",
        |status| matches!(status, Status::Playing(spoken) if spoken.sentence == 1),
    );
    std::thread::sleep(Duration::from_millis(100));
    stage.player.pause();
    let seen = stage.until("the pause", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { panic!("{seen:?}") };
    assert_eq!(paused.sentence, 1);
    assert!(paused.position_ms >= 1000, "{paused:?}");

    std::thread::sleep(Duration::from_millis(200));
    stage.player.play(None);
    let seen = stage.until("the sentence again", |status| matches!(status, Status::Playing(_)));
    let Some(Status::Playing(again)) = seen.last() else { panic!("{seen:?}") };
    assert_eq!((again.sentence, again.position_ms), (1, 0), "{seen:?}");
    assert_eq!(stage.opened.load(Ordering::SeqCst), 2);
}

#[test]
fn a_short_pause_keeps_the_speakers_and_the_place() {
    let long = "a".repeat(60);
    let stage = stage(&[&long]);
    stage.player.play(None);
    stage.until("the sentence", |status| matches!(status, Status::Playing(_)));
    std::thread::sleep(Duration::from_millis(100));
    stage.player.pause();
    stage.until("the pause", |status| matches!(status, Status::Paused(_)));
    std::thread::sleep(Duration::from_millis(100));
    stage.player.play(None);
    let seen = stage.until("the sentence again", |status| matches!(status, Status::Playing(_)));
    let Some(Status::Playing(spoken)) = seen.last() else { panic!("{seen:?}") };
    assert!(spoken.position_ms >= 1000, "{spoken:?}");
    assert_eq!(stage.opened.load(Ordering::SeqCst), 1);
}

#[test]
fn trying_again_without_speakers_is_heard_and_fails_again() {
    let stage = stage(&["aa"]);
    stage.speakers_work.store(false, Ordering::SeqCst);
    stage.player.play(None);
    stage.until("the failure", |status| matches!(status, Status::Failed { .. }));

    stage.player.play(None);
    let seen = stage.until("the second failure", |status| matches!(status, Status::Failed { .. }));
    assert!(
        matches!(
            seen.as_slice(),
            [
                Status::Preparing { sentence: 0 },
                Status::Failed { sentence: 0, problem: Problem::NoSpeakers(_) }
            ]
        ),
        "{seen:?}"
    );
}

#[test]
fn without_voices_it_says_they_are_not_ready() {
    let (tell, heard) = channel();
    let open = || -> Result<Box<dyn Output>, OutputError> { Ok(Box::new(Silent::new(SPEED))) };
    let player = Player::start(open, "first".to_string(), move |status: &Status| {
        let _ = tell.send(status.clone());
    });
    player.load(vec![Line { text: "aa".to_string(), pause_after_ms: 0 }]);
    player.play(None);
    let mut seen = Vec::new();
    while let Ok(status) = heard.recv_timeout(PATIENCE) {
        seen.push(status);
        if matches!(seen.last(), Some(Status::Failed { .. })) {
            break;
        }
    }
    assert_eq!(seen.last(), Some(&Status::Failed { sentence: 0, problem: Problem::NotReady }));
}
