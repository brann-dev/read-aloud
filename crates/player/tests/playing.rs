//! The player, heard through an output that plays nothing, with an engine that "speaks" a
//! second for every letter, at normal speed. A sentence with bars in it, such as "aaa|bb", it
//! hands over in that many pieces.
//!
//! Nothing here depends on how quick the computer is. A test that lets a text play to its
//! end uses an output twenty times faster than speakers, and asks only for what must have
//! been reported however late the player looked. A test that does something in the middle
//! of a sentence uses a clock that stands still until the test moves it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use readaloud_core::speech::{
    Lacks, Piece, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice, WordTiming,
};
use readaloud_core::wav::Sound;
use readaloud_player::{
    Line, Output, OutputError, Player, Problem, Report, Silent, Sleep, SleepTimer, Spoken, Status, TextId,
};

#[derive(Default)]
struct Fake {
    /// Every sentence it was asked for, or piece of one, with the voice.
    asked: Mutex<Vec<(String, String)>>,
    /// How long each of them might take.
    patience: Mutex<Vec<Duration>>,
    /// While this is true it is still thinking, and answers nobody but who asks for "quick". It
    /// stops when it is told to, but for "stubborn".
    thinking: Mutex<bool>,
    answered: Arc<Condvar>,
}

impl Fake {
    fn think(&self, on: bool) {
        *self.thinking.lock().unwrap() = on;
        self.answered.notify_all();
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
    fn speak(&self, _text: &str, _voice: &str, _speed: Speed) -> Result<Utterance, SpeechError> {
        panic!("the player takes sentences as they are made")
    }
    fn begin<'a>(
        &'a self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        let (text, voice) = (text.to_string(), voice.to_string());
        Ok(Box::new(Sentence { fake: self, text, voice, speed, said: 0 }))
    }
}

struct Sentence<'a> {
    fake: &'a Fake,
    text: String,
    voice: String,
    speed: Speed,
    /// How much of the text has been said, with the bar after it.
    said: usize,
}

impl Speaking for Sentence<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        let start = self.said;
        let Some(rest) = self.text.get(start..) else { return Ok(None) };
        self.fake.patience.lock().unwrap().push(patience);
        let (text, rest) = rest.split_once('|').map_or((rest, None), |(text, rest)| (text, Some(rest)));
        self.said += text.len() + 1;
        self.fake.asked.lock().unwrap().push((text.to_string(), self.voice.clone()));
        let answered = self.fake.answered.clone();
        stop.during(
            move || answered.notify_all(),
            || {
                let mut thinking = self.fake.thinking.lock().unwrap();
                while *thinking && text != "quick" && (text == "stubborn" || !stop.is_asked()) {
                    // Not for ever: it may be told to stop just before it waits.
                    thinking = self.fake.answered.wait_timeout(thinking, Duration::from_millis(5)).unwrap().0;
                }
            },
        );
        if stop.is_asked() {
            return Err(SpeechError::Stopped);
        }
        if text.starts_with("fail") {
            return Err(SpeechError::Model("it would not speak".to_string()));
        }
        if text.starts_with("gone") && self.voice != "another" {
            return Err(SpeechError::Unavailable {
                lacks: Lacks::Card,
                reason: "it was unplugged".to_string(),
            });
        }
        let length = |text: &str| self.speed.shorten(u32::try_from(text.len()).unwrap() * 1000);
        Ok(Some(Piece {
            utterance: Utterance {
                samples: vec![0.1; length(text) as usize],
                sample_rate: 1000,
                words: vec![WordTiming {
                    text: start..start + text.len(),
                    start_ms: 0,
                    end_ms: length(text),
                }],
                skipped: Vec::new(),
            },
            // One that guesses everything to take a second.
            rest_ms: rest.map(|_| 1000),
        }))
    }
}

/// What the test can see of the speakers.
#[derive(Default)]
struct Speakers {
    missing: AtomicBool,
    opened: AtomicUsize,
    closed: AtomicUsize,
    /// Sounds given to them, since the start.
    given: AtomicUsize,
    /// How loud they were told to be, each time.
    volumes: Mutex<Vec<f32>>,
}

impl Speakers {
    fn volume(&self) -> f32 {
        self.volumes.lock().unwrap().last().copied().unwrap_or(1.0)
    }
}

/// A silent output that counts.
struct Counted {
    silent: Silent,
    speakers: Arc<Speakers>,
}

impl Output for Counted {
    fn append(&mut self, samples: Vec<f32>, sample_rate: u32) {
        self.silent.append(samples, sample_rate);
        self.speakers.given.fetch_add(1, Ordering::SeqCst);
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
        self.speakers.volumes.lock().unwrap().push(volume);
    }
    fn clear(&mut self) {
        self.silent.clear();
    }
    fn healthy(&self) -> bool {
        self.silent.healthy()
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.speakers.closed.fetch_add(1, Ordering::SeqCst);
    }
}

struct Stage {
    player: Player,
    engine: Arc<Fake>,
    heard: Receiver<Status>,
    /// Which recording sounds, each time that changes.
    samples: Receiver<Option<String>>,
    /// Each word on the sleep timer.
    sleeps: Receiver<Option<SleepTimer>>,
    speakers: Arc<Speakers>,
    /// The time by which the output goes, where the test moves it.
    clock: Option<Arc<Mutex<Instant>>>,
    current: Arc<Mutex<Option<TextId>>>,
}

const SPEED: f64 = 20.0;
/// Only a player that is broken takes this long over anything.
const PATIENCE: Duration = Duration::from_secs(20);

/// The sounds go by the computer's clock, twenty times faster than they would.
fn stage(sentences: &[&str]) -> Stage {
    set_up(sentences, None)
}

/// The sounds go on only when the test says [`Stage::forward`].
fn held_stage(sentences: &[&str]) -> Stage {
    set_up(sentences, Some(Arc::new(Mutex::new(Instant::now()))))
}

fn set_up(sentences: &[&str], clock: Option<Arc<Mutex<Instant>>>) -> Stage {
    let (tell, heard) = channel();
    let (tell_sample, samples) = channel();
    let (tell_sleep, sleeps) = channel();
    let speakers = Arc::new(Speakers::default());
    let open = {
        let (speakers, clock) = (speakers.clone(), clock.clone());
        move || -> Result<Box<dyn Output>, OutputError> {
            if speakers.missing.load(Ordering::SeqCst) {
                return Err(OutputError::NoDevice("unplugged".to_string()));
            }
            speakers.opened.fetch_add(1, Ordering::SeqCst);
            let silent = match clock.clone() {
                Some(clock) => Silent::with_clock(1.0, Box::new(move || *clock.lock().unwrap())),
                None => Silent::new(SPEED),
            };
            Ok(Box::new(Counted { silent, speakers: speakers.clone() }))
        }
    };
    let current = Arc::new(Mutex::new(None));
    let expected = current.clone();
    let player = Player::start(open, "first".to_string(), move |report: Report<'_>| match report {
        Report::Status(text, status) => {
            assert_eq!(*expected.lock().unwrap(), Some(text), "it speaks of the text that is loaded");
            let _ = tell.send(status.clone());
        }
        Report::Sample(name) => {
            let _ = tell_sample.send(name.map(str::to_string));
        }
        Report::Sleep(timer) => {
            let _ = tell_sleep.send(timer);
        }
    });
    let engine = Arc::new(Fake::default());
    player.set_engine(engine.clone(), "first".to_string());
    let stage = Stage { player, engine, heard, samples, sleeps, speakers, clock, current };
    stage.load(sentences, 0);
    stage
}

fn line(text: &str) -> Line {
    Line { text: text.to_string(), pause_after_ms: 0, goes_on: false, chapter: 0 }
}

impl Stage {
    fn load(&self, sentences: &[&str], start: usize) {
        // Held while it loads, so that a report that comes at once finds the new number.
        let mut current = self.current.lock().unwrap();
        *current = Some(self.player.load(sentences.iter().map(|text| line(text)).collect(), start));
    }

    /// With so much silence after every sentence.
    fn load_with_silence(&self, sentences: &[&str], pause_after_ms: u32) {
        let mut current = self.current.lock().unwrap();
        let lines = sentences.iter().map(|text| Line { pause_after_ms, ..line(text) });
        *current = Some(self.player.load(lines.collect(), 0));
    }

    /// A text in chapters.
    fn load_chapters(&self, chapters: &[&[&str]]) {
        let mut current = self.current.lock().unwrap();
        let lines = chapters.iter().enumerate().flat_map(|(chapter, sentences)| {
            sentences.iter().map(move |text| Line { chapter, ..line(text) })
        });
        *current = Some(self.player.load(lines.collect(), 0));
    }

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

    fn until_finished(&self) -> Vec<Status> {
        self.until("the end", |status| *status == Status::Finished)
    }

    /// Pauses, and says where that was.
    fn pause(&self) -> Spoken {
        self.player.pause();
        let seen = self.until("the pause", |status| matches!(status, Status::Paused(_)));
        let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
        paused.clone()
    }

    /// Moves the time by which the sounds go.
    fn forward(&self, ms: u64) {
        *self.clock.as_ref().unwrap().lock().unwrap() += Duration::from_millis(ms);
    }

    /// Waits for something that no status tells of.
    fn wait(&self, what: &str, there: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !there(self) {
            assert!(Instant::now() < deadline, "waited for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Until this many sounds in all have been given to the speakers.
    fn wait_for_sounds(&self, count: usize) {
        self.wait("the sounds", |stage| stage.speakers.given.load(Ordering::SeqCst) >= count);
    }

    /// Plays a recording of two seconds.
    fn sample(&self, name: &str) -> Result<(), Problem> {
        self.player.sample(name.to_string(), Sound { samples: vec![0.1; 2000], sample_rate: 1000 })
    }

    /// What was said next about the recordings.
    fn next_sample(&self) -> Option<String> {
        self.samples.recv_timeout(PATIENCE).expect("it is said which recording sounds")
    }

    /// What was said next about the sleep timer: the minutes left, or that it is off.
    fn next_sleep(&self) -> Option<SleepTimer> {
        self.sleeps.recv_timeout(PATIENCE).expect("it is said how the sleep timer stands")
    }

    /// Until the reading has paused by itself, at a sentence nothing was heard of.
    fn until_asleep(&self) -> (Vec<Status>, usize) {
        let mut seen = self.until("the sleep", |status| matches!(status, Status::Paused(_)));
        let Some(Status::Paused(paused)) = seen.pop() else { unreachable!() };
        assert_eq!((paused.position_ms, paused.duration_ms), (0, 0));
        (seen, paused.sentence)
    }

    /// Nothing is given to the speakers any more: these sounds are all.
    fn assert_given(&self, count: usize) {
        self.wait_for_sounds(count);
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(self.speakers.given.load(Ordering::SeqCst), count);
    }

    fn wait_for_volume(&self, volume: f32) {
        self.wait("the loudness", |stage| (stage.speakers.volume() - volume).abs() < 0.001);
    }

    fn wait_until_given_back(&self) {
        self.wait("the speakers to be given back", |stage| {
            stage.speakers.closed.load(Ordering::SeqCst) == stage.opened()
        });
    }

    fn opened(&self) -> usize {
        self.speakers.opened.load(Ordering::SeqCst)
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.engine.asked.lock().unwrap().clone()
    }
}

fn speed(factor: f64) -> Speed {
    Speed::try_from(factor).unwrap()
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
    let seen = stage.until_finished();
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
    stage.load_with_silence(&["abcd"], 300);
    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.duration_ms, 4300);
}

#[test]
fn sentences_that_ended_between_two_looks_are_reported_in_order() {
    let stage = held_stage(&["aa", "bb", "cc", "dd", "ee"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    // Both of the sounds that were given to the output are over at the next look.
    stage.forward(60_000);
    stage.wait_for_sounds(4);
    stage.forward(60_000);
    stage.wait_for_sounds(5);
    stage.forward(60_000);
    assert_eq!(played(&stage.until_finished()), [0, 1, 2, 3, 4]);
}

#[test]
fn a_command_is_about_the_sentence_heard_then_and_not_the_one_seen_last() {
    let stage = held_stage(&["aa", "bb", "cc"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2500);
    let paused = stage.pause();
    assert_eq!((paused.sentence, paused.position_ms), (1, 500));
}

#[test]
fn pausing_keeps_the_place_and_playing_carries_on_from_it() {
    let stage = held_stage(&["aaaaaaaa", "bb"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(1200);
    let paused = stage.pause();
    assert_eq!((paused.sentence, paused.position_ms), (0, 1200));

    stage.forward(60_000);
    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(resumed)) = seen.last() else { unreachable!() };
    assert_eq!(resumed.position_ms, 1200, "nothing moved while it was paused, and it did not start again");
    stage.wait_for_sounds(2);
    stage.forward(60_000);
    assert_eq!(played(&stage.until_finished()), [1]);
    assert_eq!(stage.asked().len(), 2, "nothing was spoken twice");
}

#[test]
fn pausing_before_anything_is_heard_is_a_pause_at_that_sentence() {
    let stage = stage(&["aa", "bb"]);
    stage.engine.think(true);
    stage.player.play(Some(1));
    let paused = stage.pause();
    assert_eq!((paused.sentence, paused.duration_ms), (1, 0));
    stage.engine.think(false);
    stage.player.play(None);
    assert_eq!(played(&stage.until_finished()), [1]);
}

#[test]
fn it_jumps_to_the_sentence_that_was_asked_for() {
    let stage = held_stage(&["aa", "bb", "cc", "dd"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.wait_for_sounds(2);
    stage.player.play(Some(2));
    stage.wait_for_sounds(4);
    stage.forward(60_000);
    let seen = stage.until_finished();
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
    let stage = held_stage(&["aa", "bb", "cc"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2500);
    stage.until_playing(1);
    // Two have been given in the first voice, and the third before the voice is changed.
    stage.wait_for_sounds(3);
    stage.player.set_voice("second".to_string());
    stage.wait_for_sounds(5);
    stage.forward(60_000);
    assert_eq!(played(&stage.until_finished()), [1, 2]);
    let asked = stage.asked();
    let said = |text: &str, voice: &str| (text.to_string(), voice.to_string());
    assert!(asked.contains(&said("bb", "first")));
    assert_eq!(asked[asked.len() - 2..], [said("bb", "second"), said("cc", "second")]);
}

#[test]
fn another_engine_says_the_sentence_being_heard_again_and_reads_on() {
    let stage = held_stage(&["aa", "bb", "cc"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2500);
    stage.until_playing(1);
    stage.wait_for_sounds(3);
    let other = Arc::new(Fake::default());
    stage.player.set_engine(other.clone(), "third".to_string());
    let seen = stage.until_playing(1);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.position_ms, 0);
    stage.wait_for_sounds(5);
    stage.forward(60_000);
    assert_eq!(played(&stage.until_finished()), [2]);
    // In the voice that came with it, and nothing of it in the old one.
    let said = |text: &str| (text.to_string(), "third".to_string());
    assert_eq!(*other.asked.lock().unwrap(), [said("bb"), said("cc")]);
}

#[test]
fn another_engine_while_it_is_paused_leaves_it_paused_at_that_sentence() {
    let stage = held_stage(&["aa", "bb"]);
    stage.player.play(Some(1));
    stage.until_playing(1);
    stage.forward(700);
    assert_eq!(stage.pause().position_ms, 700);
    let other = Arc::new(Fake::default());
    stage.player.set_engine(other.clone(), "first".to_string());
    let seen = stage.until("the pause to change", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
    assert_eq!((paused.sentence, paused.position_ms, paused.duration_ms), (1, 0, 0));
    assert!(other.asked.lock().unwrap().is_empty(), "nobody has pressed Play");
    stage.player.play(None);
    stage.until_playing(1);
    assert_eq!(other.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_new_speed_says_the_sentence_being_heard_again() {
    let stage = held_stage(&["aa", "bb", "cc"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2500);
    stage.until_playing(1);
    stage.wait_for_sounds(3);
    stage.player.set_speed(speed(2.0));
    let seen = stage.until_playing(1);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!((spoken.position_ms, spoken.duration_ms), (0, 1000));
    assert_eq!(spoken.words, [WordTiming { text: 0..2, start_ms: 0, end_ms: 1000 }]);
    stage.wait_for_sounds(5);
    stage.forward(1000);
    let seen = stage.until_playing(2);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.duration_ms, 1000, "and what follows is at that speed too");
}

#[test]
fn a_new_speed_while_it_is_paused_leaves_it_paused_at_that_sentence() {
    let stage = held_stage(&["aa", "bb"]);
    stage.player.play(Some(1));
    stage.until_playing(1);
    stage.forward(700);
    assert_eq!(stage.pause().position_ms, 700);
    stage.player.set_speed(speed(0.8));
    let seen = stage.until("the pause to change", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
    assert_eq!((paused.sentence, paused.position_ms, paused.duration_ms), (1, 0, 0));
    stage.player.play(None);
    let seen = stage.until_playing(1);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.duration_ms, 2500);
}

#[test]
fn a_word_that_is_said_otherwise_is_said_so_where_it_is_ready_already() {
    let stage = held_stage(&["aa", "bb", "cc"]);
    let asked = |stage: &Stage| stage.asked().into_iter().map(|(text, _)| text).collect::<Vec<_>>();
    stage.player.play(None);
    stage.wait_for_sounds(2);
    // The last one is not in the output yet, and has been made all the same.
    stage.wait("the last sentence", |stage| stage.asked().len() == 3);
    stage.player.say_anew(|text| text == "cc");
    stage.wait("all of them again", |stage| stage.asked().len() == 6);
    assert_eq!(asked(&stage), ["aa", "bb", "cc", "aa", "bb", "cc"]);
    stage.until_playing(0);
    stage.wait_for_sounds(4);
    stage.forward(2500);
    stage.until_playing(1);
    // The first has been heard, and of the other two nothing is another now.
    stage.player.say_anew(|text| text == "aa");
    assert_eq!(stage.pause().position_ms, 500, "nobody has heard anything of it");
    assert_eq!(stage.asked().len(), 6);
}

#[test]
fn a_word_that_is_said_otherwise_while_it_is_paused_begins_its_sentence_again() {
    let stage = held_stage(&["aa", "bb"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(700);
    assert_eq!(stage.pause().position_ms, 700);
    stage.player.say_anew(|text| text == "aa");
    let seen = stage.until("the pause to change", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
    assert_eq!((paused.sentence, paused.position_ms), (0, 0));
}

#[test]
fn the_speed_it_has_already_changes_nothing() {
    let stage = held_stage(&["aa"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.player.set_speed(Speed::NORMAL);
    stage.forward(1500);
    assert_eq!(stage.pause().position_ms, 1500);
    assert_eq!(stage.asked().len(), 1);
}

#[test]
fn the_silence_after_a_sentence_is_shorter_at_a_higher_speed() {
    let stage = stage(&[]);
    stage.player.set_speed(speed(2.0));
    stage.load_with_silence(&["ab"], 300);
    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!((spoken.duration_ms, spoken.words[0].end_ms), (1150, 1000));
}

#[test]
fn listening_again_after_the_end_starts_at_the_beginning() {
    let stage = stage(&["aa", "bb"]);
    stage.player.play(None);
    stage.until_finished();
    stage.player.play(None);
    let seen = stage.until_finished();
    assert_eq!(played(&seen), [0, 1]);
}

#[test]
fn a_new_text_stops_the_old_one() {
    let stage = held_stage(&["aa", "bb"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.load(&["new"], 0);
    stage.until("it to stop", |status| *status == Status::Idle);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stage.player.status(), Status::Idle, "it does not start the new text by itself");
    let given = stage.speakers.given.load(Ordering::SeqCst);
    stage.player.play(None);
    stage.wait_for_sounds(given + 1);
    stage.forward(60_000);
    assert_eq!(played(&stage.until_finished()), [0]);
    assert_eq!(stage.asked().last(), Some(&("new".to_string(), "first".to_string())));
}

#[test]
fn a_text_begins_where_it_was_told_to() {
    let stage = stage(&[]);
    stage.load(&["aa", "bb", "cc"], 1);
    stage.player.play(None);
    assert_eq!(played(&stage.until_finished()), [1, 2]);
    stage.player.play(None);
    assert_eq!(played(&stage.until_finished()), [0, 1, 2], "listening again is from the beginning");

    stage.load(&["aa", "bb"], 9);
    stage.player.play(None);
    assert_eq!(played(&stage.until_finished()), [1], "a place past the end is the last sentence");
}

#[test]
fn one_sentence_that_cannot_be_spoken_is_left_out() {
    let stage = stage(&["aa", "fail", "cc"]);
    stage.player.play(None);
    let seen = stage.until_finished();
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
    stage.speakers.missing.store(true, Ordering::SeqCst);
    stage.player.play(None);
    let seen = stage.until("the failure", |status| matches!(status, Status::Failed { .. }));
    assert!(
        matches!(seen.last(), Some(Status::Failed { sentence: 0, problem: Problem::NoSpeakers(_) })),
        "{seen:?}"
    );

    stage.speakers.missing.store(false, Ordering::SeqCst);
    stage.player.play(None);
    let seen = stage.until_finished();
    assert_eq!(played(&seen), [0, 1]);
}

#[test]
fn the_speakers_are_given_back_after_the_end_and_taken_again_to_listen_again() {
    let stage = stage(&["aa", "bb"]);
    stage.player.rest_after(Duration::from_millis(50));
    stage.player.play(None);
    stage.until_finished();
    assert_eq!(stage.opened(), 1);

    stage.wait_until_given_back();
    stage.player.play(None);
    assert_eq!(played(&stage.until_finished()), [0, 1]);
    assert_eq!(stage.opened(), 2);
}

#[test]
fn after_a_long_pause_the_sentence_starts_again() {
    let stage = held_stage(&["aa", "bbbb", "cc"]);
    stage.player.rest_after(Duration::from_millis(50));
    stage.player.play(Some(1));
    stage.until_playing(1);
    stage.forward(1500);
    let paused = stage.pause();
    assert_eq!((paused.sentence, paused.position_ms), (1, 1500));

    stage.wait_until_given_back();
    stage.player.play(None);
    let seen = stage.until("the sentence again", |status| matches!(status, Status::Playing(_)));
    let Some(Status::Playing(again)) = seen.last() else { unreachable!() };
    assert_eq!((again.sentence, again.position_ms), (1, 0), "{seen:?}");
    assert_eq!(stage.opened(), 2);
}

#[test]
fn a_short_pause_keeps_the_speakers() {
    let stage = held_stage(&["aaaa"]);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(1500);
    stage.pause();
    std::thread::sleep(Duration::from_millis(100));
    stage.player.play(None);
    let seen = stage.until_playing(0);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.position_ms, 1500);
    assert_eq!(stage.opened(), 1);
}

#[test]
fn trying_again_without_speakers_is_heard_and_fails_again() {
    let stage = stage(&["aa"]);
    stage.speakers.missing.store(true, Ordering::SeqCst);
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
    let player = Player::start(open, "first".to_string(), move |report: Report<'_>| {
        if let Report::Status(_, status) = report {
            let _ = tell.send(status.clone());
        }
    });
    player.load(vec![line("aa")], 0);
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

/// What was said while a sentence was heard: the sentence, how far into it the voice was, how
/// long it was said to be, and when the last word of it ends that is known.
fn told(statuses: &[Status]) -> Vec<(usize, u32, u32, u32)> {
    let told = |status: &Status| match status {
        Status::Playing(Spoken { sentence, position_ms, duration_ms, words }) => {
            Some((*sentence, *position_ms, *duration_ms, words.last().map_or(0, |word| word.end_ms)))
        }
        _ => None,
    };
    statuses.iter().filter_map(told).collect()
}

#[test]
fn the_words_of_a_sentence_in_pieces_run_on_and_are_told_before_they_are_heard() {
    let stage = held_stage(&["aaa|bb|c", "dd"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(3500);
    stage.wait_for_sounds(3);
    stage.forward(2000);
    stage.wait_for_sounds(4);
    stage.forward(500);
    let seen = stage.until_playing(1);
    assert_eq!(
        told(&seen),
        [
            // As much as there is, and a second for the rest.
            (0, 0, 3000 + 1000, 3000),
            (0, 0, 5000 + 1000, 5000),
            (0, 3500, 6000, 6000),
            (1, 0, 2000, 2000)
        ]
    );
    let Status::Playing(whole) = &seen[seen.len() - 2] else { panic!("{seen:?}") };
    let word = |text, start_ms, end_ms| WordTiming { text, start_ms, end_ms };
    assert_eq!(whole.words, [word(0..3, 0, 3000), word(4..6, 3000, 5000), word(7..8, 5000, 6000)]);
    assert!(!seen[1..].iter().any(|status| matches!(status, Status::Preparing { .. })), "{seen:?}");
}

#[test]
fn the_beginning_of_a_sentence_is_heard_while_the_rest_is_made() {
    let stage = held_stage(&["quick|bb|c"]);
    stage.engine.think(true);
    stage.player.play(None);
    assert_eq!(told(&stage.until_playing(0)), [(0, 0, 5000 + 1000, 5000)]);
    stage.forward(1000);
    stage.engine.think(false);
    let seen = stage.until("more of it", |status| matches!(status, Status::Playing(_)));
    assert_eq!(told(&seen), [(0, 1000, 7000 + 1000, 7000)]);
    stage.forward(5000);
    let seen = stage.until("all of it", |status| matches!(status, Status::Playing(_)));
    assert_eq!(told(&seen), [(0, 6000, 8000, 8000)]);
}

#[test]
fn when_the_rest_of_a_sentence_is_late_it_is_waited_for_and_goes_on_where_it_was() {
    let stage = held_stage(&["quick|bb", "c"]);
    stage.engine.think(true);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(60_000);
    let waiting = Status::Preparing { sentence: 0 };
    stage.until("it to wait", |status| *status == waiting);
    // A pause in the middle of that keeps the place too.
    let paused = stage.pause();
    assert_eq!((paused.sentence, paused.position_ms), (0, 5000));
    stage.player.play(None);
    stage.until("it to wait again", |status| *status == waiting);
    stage.engine.think(false);
    let seen = stage.until_playing(0);
    assert_eq!(told(&seen), [(0, 5000, 7000, 7000)]);
    stage.wait_for_sounds(3);
    stage.forward(2000);
    assert_eq!(told(&stage.until_playing(1)), [(1, 0, 1000, 1000)]);
}

#[test]
fn pieces_and_sentences_that_ended_between_two_looks_are_reported_in_order() {
    let stage = held_stage(&["a|b", "c", "d|e|f", "g"]);
    stage.player.play(None);
    for sounds in [2, 4, 6, 7] {
        stage.wait_for_sounds(sounds);
        stage.forward(60_000);
    }
    let mut heard = played(&stage.until_finished());
    heard.dedup();
    assert_eq!(heard, [0, 1, 2, 3]);
}

#[test]
fn the_silence_after_a_sentence_comes_after_its_last_piece() {
    let stage = held_stage(&[]);
    stage.load_with_silence(&["ab|c"], 300);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    let seen =
        stage.until("all of it", |status| matches!(status, Status::Playing(all) if all.words.len() == 2));
    assert_eq!(told(&seen), [(0, 0, 2000 + 1000 + 300, 2000), (0, 0, 3300, 3000)]);
}

#[test]
fn a_sentence_that_breaks_off_has_its_silence_too() {
    // Nothing is left to say at the end of the first, and the end of the second fails.
    let stage = held_stage(&[]);
    stage.load_with_silence(&["aa|", "bb|fail", "c"], 300);
    stage.player.play(None);
    let begins = |sentence| told(&stage.until_playing(sentence)).last().map(|(_, position, ..)| *position);
    stage.wait_for_sounds(2);
    stage.forward(2299);
    assert_eq!(stage.pause().position_ms, 2299, "it is not over yet");
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(1);
    assert_eq!(begins(1), Some(0));
    stage.wait_for_sounds(4);
    stage.forward(2300);
    assert_eq!(begins(2), Some(0));
}

#[test]
fn a_sentence_that_breaks_off_after_all_before_it_was_heard_has_its_silence_then() {
    let stage = held_stage(&[]);
    stage.load_with_silence(&["quick|fail", "c"], 300);
    stage.engine.think(true);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(5000);
    stage.until("it to wait", |status| *status == Status::Preparing { sentence: 0 });
    stage.engine.think(false);
    assert_eq!(told(&stage.until_playing(0)), [(0, 5000, 5300, 5000)]);
    stage.wait_for_sounds(3);
    stage.forward(300);
    assert_eq!(told(&stage.until_playing(1)), [(1, 0, 1300, 1000)]);
}

#[test]
fn in_the_silence_after_a_sentence_a_pause_keeps_the_rest_of_it_and_a_skip_does_not_wait_for_it() {
    let stage = held_stage(&[]);
    stage.load_with_silence(&["aa", "bb", "cc"], 1200);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2600);
    let paused = stage.pause();
    assert_eq!((paused.sentence, paused.position_ms, paused.duration_ms), (0, 2600, 3200));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(599);
    assert_eq!(stage.pause().position_ms, 3199);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(1);
    stage.until_playing(1);

    stage.forward(2100);
    stage.player.play(Some(2));
    assert_eq!(told(&stage.until_playing(2)).last(), Some(&(2, 0, 3200, 2000)), "it begins at once");
}

#[test]
fn nobody_waits_for_a_sentence_that_was_left() {
    // It thinks about the second piece for ever, and then about the other sentences.
    let stage = held_stage(&["quick|bb", "cc", "quick", "quick"]);
    stage.engine.think(true);
    stage.player.play(None);
    stage.until_playing(0);
    stage.wait("the second piece to be begun", |stage| stage.asked().len() == 2);
    stage.player.play(Some(1));
    stage.wait("the other sentence to be begun", |stage| stage.asked().len() == 3);
    stage.player.play(Some(2));
    let seen = stage.until_playing(2);
    assert_eq!(played(&seen), [2], "{seen:?}");
    stage.wait_for_sounds(3);
    let asked: Vec<String> = stage.asked().into_iter().map(|(text, _)| text).collect();
    assert_eq!(asked, ["quick", "bb", "cc", "quick", "quick"], "and nothing else was made meanwhile");
}

#[test]
fn nor_for_an_engine_that_does_not_stop_at_once() {
    // As when it is in the middle of a sentence for a phone, and does not come to this one.
    let stage = held_stage(&["stubborn", "quick"]);
    stage.engine.think(true);
    stage.player.play(None);
    stage.wait("the engine to be asked", |stage| stage.asked().len() == 1);
    stage.player.play(Some(1));
    stage.until_playing(1);
    stage.sample("heart").unwrap();
    assert_eq!(stage.next_sample(), sampled("heart"));
    stage.engine.think(false);
}

#[test]
fn a_piece_may_take_less_time_the_less_there_is_to_hear() {
    let stage = held_stage(&["quick|b|c"]);
    stage.engine.think(true);
    stage.player.play(None);
    stage.until_playing(0);
    stage.wait("the second piece to be begun", |stage| stage.asked().len() == 2);
    // Of the first one a second is left when the second is there, which is one second too.
    stage.forward(4000);
    // Between the two pauses the player has looked how much is left.
    stage.pause();
    stage.player.play(None);
    assert_eq!(stage.pause().position_ms, 4000);
    stage.engine.think(false);
    stage.wait("the third piece to be begun", |stage| stage.asked().len() == 3);
    let given = stage.engine.patience.lock().unwrap().clone();
    assert!(
        given[1] > 2 * given[0] && given[1] < Duration::from_secs(5),
        "five seconds are ready: {given:?}"
    );
    assert_eq!(given[2], given[0], "there is no more time than for somebody who waits");
}

#[test]
fn a_new_voice_says_all_of_a_sentence_again_that_was_heard_in_pieces() {
    let stage = held_stage(&["aa|bb|cc"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(3000);
    stage.wait_for_sounds(3);
    stage.until("all of it", |status| matches!(status, Status::Playing(all) if all.words.len() == 3));
    stage.player.set_voice("second".to_string());
    assert_eq!(told(&stage.until_playing(0)), [(0, 0, 3000, 2000)]);
    let said_by_second = |stage: &Stage| stage.asked().iter().filter(|(_, voice)| voice == "second").count();
    stage.wait("the new voice", |stage| said_by_second(stage) == 3);
}

#[test]
fn a_piece_that_cannot_be_spoken_ends_its_sentence_and_the_next_one_follows() {
    let stage = held_stage(&["aaa|fail|bb", "c"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(3000);
    let seen = stage.until_playing(1);
    assert_eq!(told(&seen), [(0, 0, 4000, 3000), (0, 0, 3000, 3000), (1, 0, 1000, 1000)]);
    let asked: Vec<String> = stage.asked().into_iter().map(|(text, _)| text).collect();
    assert_eq!(asked, ["aaa", "fail", "c"]);
}

#[test]
fn a_piece_that_fails_after_all_before_it_was_heard_does_not_hold_up_the_rest() {
    let stage = held_stage(&["quick|fail", "c"]);
    stage.engine.think(true);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(5000);
    stage.until("it to wait", |status| *status == Status::Preparing { sentence: 0 });
    stage.engine.think(false);
    assert_eq!(played(&stage.until_playing(1)), [1]);
}

#[test]
fn a_sentence_with_nothing_to_say_at_its_end_is_over_all_the_same() {
    let stage = held_stage(&["aa|", "b"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2000);
    assert_eq!(told(&stage.until_playing(1)).last(), Some(&(1, 0, 1000, 1000)));
}

#[test]
fn three_sentences_in_a_row_that_break_off_stop_it() {
    let stage = stage(&["a|fail", "b|fail", "c|fail", "d"]);
    stage.player.play(None);
    let seen = stage.until("it to give up", |status| matches!(status, Status::Failed { .. }));
    assert!(
        matches!(seen.last(), Some(Status::Failed { sentence: 2, problem: Problem::Speech(_) })),
        "{seen:?}"
    );
}

#[test]
fn it_does_not_go_to_sleep_in_the_middle_of_a_sentence_in_pieces() {
    let stage = held_stage(&["aaaa|bbbb|cccc", "dddd", "ee"]);
    stage.player.set_sleep(after(3));
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(4500);
    // The time was over in the first piece. All of the sentence is said, and nothing after it.
    stage.assert_given(3);
    assert!(matches!(stage.player.status(), Status::Playing(_)));
    stage.forward(7500);
    let (seen, sentence) = stage.until_asleep();
    assert_eq!((played(&seen).iter().all(|sentence| *sentence == 0), sentence), (true, 1), "{seen:?}");
}

#[test]
fn the_timer_counts_a_sentence_in_pieces_as_long_as_it_was() {
    let stage = held_stage(&["aaaa|bbbb|cccc", "dddd", "ee"]);
    stage.player.set_sleep(after(14));
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(4500);
    stage.wait_for_sounds(3);
    stage.forward(4000);
    stage.wait_for_sounds(4);
    // Twelve seconds of it, and four of the next: the time is over two seconds into that.
    stage.forward(3500);
    stage.until_playing(1);
    stage.forward(3999);
    stage.assert_given(4);
    stage.forward(1);
    assert_eq!(stage.until_asleep(), (vec![], 2));
}

fn sampled(name: &str) -> Option<String> {
    Some(name.to_string())
}

#[test]
fn a_recording_needs_no_engine_and_no_text_and_says_when_it_is_over() {
    let clock = Arc::new(Mutex::new(Instant::now()));
    let now = clock.clone();
    let (tell, reports) = channel();
    let open = move || -> Result<Box<dyn Output>, OutputError> {
        let now = now.clone();
        Ok(Box::new(Silent::with_clock(1.0, Box::new(move || *now.lock().unwrap()))))
    };
    let player = Player::start(open, "first".to_string(), move |report: Report<'_>| {
        let _ = tell.send(format!("{report:?}"));
    });
    player.sample("heart".to_string(), Sound { samples: vec![0.1; 2000], sample_rate: 1000 }).unwrap();
    assert_eq!(reports.recv_timeout(PATIENCE).unwrap(), r#"Sample(Some("heart"))"#);
    *clock.lock().unwrap() += Duration::from_millis(1999);
    assert!(reports.recv_timeout(Duration::from_millis(60)).is_err(), "it is not over yet");
    *clock.lock().unwrap() += Duration::from_millis(1);
    assert_eq!(reports.recv_timeout(PATIENCE).unwrap(), "Sample(None)");
    assert_eq!(player.status(), Status::Idle);
}

#[test]
fn a_recording_pauses_the_reading_which_does_not_go_on_by_itself() {
    let stage = held_stage(&["aaaa", "bbbb", "cc"]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(5000);
    stage.until_playing(1);
    stage.wait_for_sounds(3);
    stage.sample("heart").unwrap();
    let seen = stage.until("the pause", |status| matches!(status, Status::Paused(_)));
    let Some(Status::Paused(paused)) = seen.last() else { unreachable!() };
    assert_eq!((paused.sentence, paused.position_ms), (1, 1000));
    assert_eq!(stage.next_sample(), sampled("heart"));

    stage.forward(2000);
    assert_eq!(stage.next_sample(), None);
    std::thread::sleep(Duration::from_millis(60));
    assert!(matches!(stage.player.status(), Status::Paused(_)));

    // What had been made ready of the sentence is gone: it is said from its beginning.
    stage.player.play(None);
    let seen = stage.until_playing(1);
    let Some(Status::Playing(again)) = seen.last() else { unreachable!() };
    assert_eq!(again.position_ms, 0);
    stage.wait_for_sounds(3 + 1 + 2);
    stage.forward(60_000);
    assert_eq!(played(&stage.until_finished()), [2], "and nothing after it is left out");
    assert_eq!(stage.opened(), 1, "through the same speakers");
}

#[test]
fn a_recording_does_not_wait_for_the_sentence_that_is_being_made_ready() {
    let stage = held_stage(&["aa", "bb"]);
    stage.engine.think(true);
    stage.player.play(Some(1));
    stage.until("it to get ready", |status| *status == Status::Preparing { sentence: 1 });
    stage.wait("the engine to be asked", |stage| !stage.asked().is_empty());
    stage.sample("heart").unwrap();
    assert_eq!(stage.next_sample(), sampled("heart"));
    stage.forward(2000);
    assert_eq!(stage.next_sample(), None, "also its end is noticed while the engine thinks");
    stage.engine.think(false);
    stage.player.play(None);
    stage.until_playing(1);
}

#[test]
fn another_recording_takes_the_place_of_the_first() {
    let stage = held_stage(&["aa"]);
    stage.sample("heart").unwrap();
    stage.forward(1500);
    stage.sample("emma").unwrap();
    stage.forward(1500);
    std::thread::sleep(Duration::from_millis(60));
    stage.player.stop_sample();
    let said = [stage.next_sample(), stage.next_sample(), stage.next_sample(), stage.next_sample()];
    assert_eq!(said, [sampled("heart"), None, sampled("emma"), None]);
    stage.player.stop_sample();
    std::thread::sleep(Duration::from_millis(60));
    assert!(stage.samples.try_recv().is_err(), "stopping what does not sound is nothing to tell");
}

#[test]
fn playing_the_text_stops_a_recording() {
    let stage = held_stage(&["aa", "bb"]);
    stage.sample("heart").unwrap();
    stage.forward(500);
    stage.player.play(None);
    stage.until_playing(0);
    assert_eq!([stage.next_sample(), stage.next_sample()], [sampled("heart"), None]);
    // Only the text is left in the output: the recording had a second and a half to go.
    stage.wait_for_sounds(3);
    stage.forward(2000);
    let seen = stage.until_playing(1);
    let Some(Status::Playing(spoken)) = seen.last() else { unreachable!() };
    assert_eq!(spoken.position_ms, 0);
}

#[test]
fn a_new_voice_speed_or_text_leaves_a_recording_alone() {
    let stage = held_stage(&["aa"]);
    stage.sample("heart").unwrap();
    stage.player.set_voice("second".to_string());
    stage.player.set_speed(speed(1.5));
    stage.load(&["bb"], 0);
    stage.forward(1999);
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(stage.next_sample(), sampled("heart"));
    assert!(stage.samples.try_recv().is_err(), "it still sounds");
    stage.forward(1);
    assert_eq!(stage.next_sample(), None);
}

#[test]
fn a_recording_without_speakers_is_refused_with_the_reason() {
    let stage = held_stage(&["aa"]);
    stage.speakers.missing.store(true, Ordering::SeqCst);
    assert!(matches!(stage.sample("heart"), Err(Problem::NoSpeakers(_))));
    assert!(stage.samples.try_recv().is_err());
    stage.speakers.missing.store(false, Ordering::SeqCst);
    stage.sample("heart").unwrap();
    assert_eq!(stage.next_sample(), sampled("heart"));
}

#[test]
fn the_speakers_are_given_back_after_a_recording_and_not_during_it() {
    let stage = held_stage(&["aa"]);
    stage.player.rest_after(Duration::from_millis(50));
    stage.sample("heart").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(stage.speakers.closed.load(Ordering::SeqCst), 0);
    stage.forward(2000);
    stage.wait_until_given_back();
    assert_eq!([stage.next_sample(), stage.next_sample()], [sampled("heart"), None]);
}

const fn after(seconds: u64) -> Option<Sleep> {
    Some(Sleep::After(Duration::from_secs(seconds)))
}

/// How a timer stands that was set to so many seconds.
fn left(seconds: u64, minutes: u32) -> Option<SleepTimer> {
    after(seconds).map(|set| SleepTimer { set, minutes_left: Some(minutes) })
}

const CHAPTER: Option<SleepTimer> = Some(SleepTimer { set: Sleep::EndOfChapter, minutes_left: None });

#[test]
fn it_goes_to_sleep_at_the_end_of_the_sentence_in_which_the_time_runs_out() {
    let stage = held_stage(&["aaaa", "bbbb", "cccc", "dddd"]);
    stage.player.set_sleep(after(6));
    assert_eq!(stage.next_sleep(), left(6, 1));
    stage.player.play(None);
    // The time is over in the second: the third is not even given to the speakers.
    stage.wait_for_sounds(2);
    stage.forward(4000);
    stage.until_playing(1);
    stage.forward(3999);
    stage.assert_given(2);
    assert!(matches!(stage.player.status(), Status::Playing(_)), "the sentence is said to its end");
    stage.forward(1);
    assert_eq!(stage.until_asleep(), (vec![], 2));
    assert_eq!(stage.next_sleep(), None, "the timer has done its work");

    stage.player.play(None);
    stage.until_playing(2);
    stage.wait_for_sounds(4);
    stage.forward(8000);
    assert_eq!(played(&stage.until_finished()), [3]);
    assert_eq!(stage.asked().len(), 4, "nothing was spoken twice");
}

#[test]
fn the_timer_counts_what_is_heard_and_nothing_else() {
    let stage = held_stage(&["aaaaaaaaaa", "bbbbbbbbbb", "cc"]);
    stage.player.set_sleep(after(12));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(3000);
    stage.pause();
    stage.forward(600_000);
    // Three seconds have been heard, and after the jump the whole of the second is.
    stage.player.play(Some(1));
    stage.until_playing(1);
    stage.forward(8000);
    assert_eq!(stage.pause().sentence, 1);
    stage.player.play(None);
    stage.until_playing(1);
    stage.forward(2000);
    assert_eq!(stage.until_asleep(), (vec![], 2));
}

#[test]
fn every_minute_of_the_timer_is_told_once() {
    let stage = held_stage(&["a".repeat(200).as_str(), "b"]);
    stage.player.set_sleep(after(150));
    assert_eq!(stage.next_sleep(), left(150, 3));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(29_999);
    std::thread::sleep(Duration::from_millis(60));
    assert!(stage.sleeps.try_recv().is_err(), "nothing has changed that is shown");
    stage.forward(1);
    assert_eq!(stage.next_sleep(), left(150, 2));
    stage.forward(60_000);
    assert_eq!(stage.next_sleep(), left(150, 1));
    stage.forward(110_000);
    stage.until_asleep();
    assert_eq!(stage.next_sleep(), None);

    stage.player.set_sleep(after(60));
    assert_eq!(stage.next_sleep(), left(60, 1));
    stage.player.set_sleep(None);
    assert_eq!(stage.next_sleep(), None);
}

#[test]
fn it_pauses_where_the_chapter_ends_and_goes_on_into_the_next_when_it_is_played() {
    let stage = held_stage(&[]);
    stage.load_chapters(&[&["aa", "bb"], &["cc", "dd"]]);
    stage.player.set_sleep(Some(Sleep::EndOfChapter));
    assert_eq!(stage.next_sleep(), CHAPTER);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.forward(2000);
    stage.until_playing(1);
    stage.assert_given(2);
    stage.forward(2000);
    assert_eq!(stage.until_asleep(), (vec![], 2));
    assert_eq!(stage.next_sleep(), None);

    stage.player.play(None);
    stage.until_playing(2);
    stage.wait_for_sounds(4);
    stage.forward(4000);
    stage.until_finished();
}

#[test]
fn the_end_of_the_chapter_can_still_be_chosen_in_its_last_sentence() {
    let stage = held_stage(&[]);
    stage.load_chapters(&[&["aa"], &["bb"]]);
    stage.player.play(None);
    stage.wait_for_sounds(2);
    stage.until_playing(0);
    stage.forward(1000);
    stage.player.set_sleep(Some(Sleep::EndOfChapter));
    assert_eq!(stage.next_sleep(), CHAPTER);
    stage.forward(1000);
    assert_eq!(stage.until_asleep(), (vec![], 1), "the next chapter is not said to have begun");
    stage.player.play(None);
    stage.until_playing(1);
}

#[test]
fn a_chapter_ends_also_where_its_last_sentence_cannot_be_spoken() {
    let stage = held_stage(&[]);
    stage.load_chapters(&[&["aa", "fail"], &["bb"]]);
    stage.player.set_sleep(Some(Sleep::EndOfChapter));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(2000);
    let (_, sentence) = stage.until_asleep();
    assert_eq!(sentence, 2);
}

#[test]
fn it_goes_to_sleep_without_waiting_for_a_sentence_that_is_not_ready() {
    for sleep in [Some(Sleep::EndOfChapter), after(3)] {
        let stage = held_stage(&[]);
        stage.load_chapters(&[&["quick"], &["bb"]]);
        stage.engine.think(true);
        stage.player.set_sleep(sleep);
        stage.player.play(None);
        stage.until_playing(0);
        stage.forward(5000);
        assert_eq!(stage.until_asleep(), (vec![], 1), "{sleep:?}");
        stage.engine.think(false);
    }
}

#[test]
fn at_the_end_of_the_text_only_a_timer_that_has_time_left_stays_on() {
    let stage = held_stage(&["aa"]);
    for (sleep, told) in [(Some(Sleep::EndOfChapter), CHAPTER), (after(1), left(1, 1))] {
        stage.player.set_sleep(sleep);
        assert_eq!(stage.next_sleep(), told);
        stage.player.play(None);
        stage.until_playing(0);
        stage.forward(2000);
        stage.until_finished();
        assert_eq!(stage.next_sleep(), None);
    }

    stage.player.set_sleep(after(90));
    assert_eq!(stage.next_sleep(), left(90, 2));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(2000);
    stage.until_finished();
    stage.load(&["b".repeat(28).as_str(), "c"], 0);
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(28_000);
    assert_eq!(stage.next_sleep(), left(90, 1), "it goes on in the next text where it was");
}

#[test]
fn the_reading_goes_on_when_the_timer_is_turned_off_in_time() {
    let stage = held_stage(&["aaaa", "bbbb"]);
    stage.player.set_sleep(after(3));
    stage.player.play(None);
    stage.until_playing(0);
    stage.wait("the second to be spoken", |stage| stage.asked().len() == 2);
    stage.assert_given(1);
    stage.player.set_sleep(None);
    stage.wait_for_sounds(2);
    stage.forward(4000);
    assert_eq!(played(&stage.until_playing(1)), [1]);
    assert_eq!(stage.asked().len(), 2, "what was held back was kept");
}

#[test]
fn whoever_goes_elsewhere_when_the_time_is_over_hears_a_sentence_there() {
    let stage = held_stage(&["aaaa", "bb", "cc", "dd"]);
    stage.player.set_sleep(after(3));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(3500);
    stage.player.play(Some(2));
    stage.until_playing(2);
    stage.forward(2000);
    assert_eq!(stage.until_asleep(), (vec![], 3));
}

#[test]
fn the_voice_gets_quieter_in_the_last_minute_and_is_as_loud_as_ever_afterwards() {
    let stage = held_stage(&["a".repeat(100).as_str(), "bb", "cc"]);
    stage.player.set_sleep(after(90));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(30_000);
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(stage.speakers.volume(), 1.0);
    let quieter = |decibels: f32| 10_f32.powf(-decibels / 20.0);
    stage.forward(20_000);
    stage.wait_for_volume(quieter(10.0));
    stage.forward(40_000);
    stage.wait_for_volume(quieter(30.0));

    // A recording is as loud as it is, and the timer is still there after it.
    stage.sample("heart").unwrap();
    assert_eq!(stage.speakers.volume(), 1.0);
    stage.player.play(None);
    stage.until_playing(0);
    stage.wait_for_volume(quieter(30.0));

    stage.forward(100_000);
    stage.until_asleep();
    let quiet = stage.speakers.volumes.lock().unwrap().len();
    stage.player.play(None);
    stage.until_playing(1);
    assert_eq!(stage.speakers.volumes.lock().unwrap()[quiet..], [1.0]);
}

#[test]
fn the_voice_comes_back_without_a_jump_when_the_timer_is_turned_off() {
    let stage = held_stage(&["a".repeat(100).as_str()]);
    stage.player.set_sleep(after(60));
    stage.player.play(None);
    stage.until_playing(0);
    stage.forward(60_000);
    stage.wait("the voice to be quiet", |stage| stage.speakers.volume() < 0.04);
    stage.player.set_sleep(None);
    stage.wait_for_volume(1.0);
    let volumes = stage.speakers.volumes.lock().unwrap();
    let quietest = volumes.iter().position(|&volume| volume < 0.04).unwrap();
    assert!(
        volumes[quietest..].is_sorted_by(|before, after| before < after && *after < before * 1.3),
        "{volumes:?}"
    );
}

#[test]
fn a_reading_whose_engine_can_say_nothing_any_more_goes_on_with_another_one() {
    let stage = stage(&["one", "gone two", "gone three", "four"]);
    stage.player.play(None);
    stage.until_playing(0);
    let waiting = stage.until("the wait", |status| matches!(status, Status::Preparing { sentence: 1 }));
    assert!(!waiting.iter().any(|status| matches!(status, Status::Failed { .. })));
    assert_eq!(stage.engine.asked.lock().unwrap().len(), 2, "it is not asked for what comes after");
    stage.player.set_engine(stage.engine.clone(), "another".to_string());
    stage.until_playing(1);
    let rest = stage.until_finished();
    let heard = |wanted: usize| {
        rest.iter().any(|status| matches!(status, Status::Playing(spoken) if spoken.sentence == wanted))
    };
    assert!(heard(2) && heard(3), "no sentence is left out: {rest:?}");
}

#[test]
fn without_another_engine_it_says_what_is_lacking_and_play_tries_again() {
    let stage = stage(&["one", "gone two"]);
    stage.player.another_engine_within(Duration::from_millis(50));
    stage.player.play(None);
    let failed = |status: &Status| {
        matches!(
            status,
            Status::Failed { sentence: 1, problem: Problem::Unavailable { lacks: Lacks::Card, .. } }
        )
    };
    stage.until("the end of the wait", failed);
    stage.player.play(None);
    stage.until("one more", failed);
    assert_eq!(stage.engine.asked.lock().unwrap().len(), 3);
}
