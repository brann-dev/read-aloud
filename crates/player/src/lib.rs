//! Playing a text aloud.
//!
//! A [`Player`] has a thread of its own. It takes sentences as they are made ready
//! (`readaloud_core::narrate`), whole or in pieces, gives them to an [`Output`] one ahead of
//! the listener so that there is no gap, and says through its listener where the voice is:
//! which sentence, and when each of its words is said.
//!
//! It also plays recordings of the voices, through the same output and never at the same
//! time ([`Player::sample`]), and can be told to pause by itself ([`Player::set_sleep`]).

pub mod output;
mod sleep;
mod sounding;
mod speakers;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use readaloud_core::narrate::{Ahead, Narration, Next, Sentence};
use readaloud_core::speech::{Lacks, Piece, SpeechEngine, SpeechError, Speed, WordTiming};
use readaloud_core::wav::Sound;

pub use output::{Output, OutputError, Silent};
use sleep::Countdown;
pub use sleep::{Sleep, SleepTimer};
use sounding::Sounding;
pub use speakers::Speakers;

/// How often the player looks at the output. A sentence is noticed to have begun at most
/// this long after it did.
const LOOK_EVERY: Duration = Duration::from_millis(15);
/// Sounds kept in the output: the one being heard and the next, so they join without a gap.
const SOUNDS_IN_OUTPUT: usize = 2;
/// What is kept ready beyond those. The sentences are for a change of voice to waste little;
/// the half minute is for a long sentence that comes after a few short ones: it takes a slow
/// computer that long to say, and would be cut in pieces.
const AHEAD: Ahead = Ahead { sentences: 3, sound: Duration::from_secs(30) };
/// The speakers are given back after this long without sound: a stream that is open keeps
/// a computer that was left alone from going to sleep, also while it plays nothing.
const REST_AFTER: Duration = Duration::from_secs(30);
/// After this many sentences in a row that could not be spoken, something is wrong with
/// more than a sentence, and the player stops and says so.
const FAILURES_IN_A_ROW: usize = 3;
/// When the engine can say nothing at all any more, whoever gave it to the player may give it another one:
/// so long the listener waits for that, and the reading then goes on. After it, the player says so.
const ANOTHER_ENGINE_WITHIN: Duration = Duration::from_secs(20);
/// How much louder the voice gets with every look when it is to be louder again. From the
/// quietest to its full loudness it takes a quarter of a second: at once, it would crack.
const LOUDER_BY: f32 = 1.25;

/// Which of the texts it was given the player speaks of. What it reports about one text can
/// arrive after another was loaded, and this tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextId(u64);

/// One sentence to say, and the silence to leave after it at normal speed, on top of the little that the
/// engine leaves at its end (`readaloud_core::pauses`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub pause_after_ms: u32,
    /// The next one is in the same paragraph.
    pub goes_on: bool,
    /// Which chapter of the text it is in, by any number that is another one for the next.
    pub chapter: usize,
}

/// A sentence that is being heard, or was when the player was paused. While the end of it is
/// still being made, it is reported again with every piece that is ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spoken {
    pub sentence: usize,
    /// How far into it the voice was when this was reported.
    pub position_ms: u32,
    /// Until all of it has been made, a guess, and never less than what has been.
    pub duration_ms: u32,
    /// Each word's place in the sentence's text, in bytes, and when it is said. Only those that
    /// have been made: the others come before they are heard.
    pub words: Vec<WordTiming>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Nothing has been asked for yet.
    Idle,
    /// The listener is waiting for this sentence to be made ready, or for the rest of it.
    Preparing {
        sentence: usize,
    },
    Playing(Spoken),
    Paused(Spoken),
    /// The last sentence has been heard.
    Finished,
    Failed {
        sentence: usize,
        problem: Problem,
    },
}

/// What the player tells its listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report<'a> {
    /// Where the voice is in this text.
    Status(TextId, &'a Status),
    /// The recording that sounds now, by the name it was given, or that none does any more.
    Sample(Option<&'a str>),
    /// The sleep timer, each time another minute of it has begun and when it is set, or that
    /// it is off: also by itself, when it has done its work.
    Sleep(Option<SleepTimer>),
}

/// Why playing stopped by itself, or did not begin.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("{0}")]
    NoSpeakers(String),
    #[error("the voices are not ready")]
    NotReady,
    #[error("{0}")]
    Speech(String),
    /// The engine cannot speak any more, and there was no other.
    #[error("{detail}")]
    Unavailable { lacks: Lacks, detail: String },
}

enum Command {
    Engine { engine: Arc<dyn SpeechEngine>, voice: String },
    Load { text: TextId, lines: Vec<Line>, start: usize },
    Voice(String),
    Speed(Speed),
    SayAnew(Box<dyn Fn(&str) -> bool + Send>),
    Play(Option<usize>),
    Pause,
    Sample { name: String, sound: Sound, begun: Sender<Result<(), Problem>> },
    StopSample,
    Sleep(Option<Sleep>),
    RestAfter(Duration),
    AnotherEngineWithin(Duration),
    Quit,
}

/// The handle to the playing thread. Dropping it stops the sound.
pub struct Player {
    commands: Sender<Command>,
    status: Arc<Mutex<Status>>,
    /// How many texts it has been given.
    texts: AtomicU64,
    thread: Option<JoinHandle<()>>,
}

impl Player {
    /// Starts the thread. `open` gives it the speakers when it first needs them, and again
    /// after they have gone; `listener` hears every change, on that thread.
    pub fn start<O, L>(open: O, voice: String, listener: L) -> Self
    where
        O: Fn() -> Result<Box<dyn Output>, OutputError> + Send + 'static,
        L: Fn(Report<'_>) + Send + 'static,
    {
        let (commands, inbox) = channel();
        let status = Arc::new(Mutex::new(Status::Idle));
        let shared = status.clone();
        let thread = std::thread::Builder::new()
            .name("player".to_string())
            .spawn(move || Worker::new(open, voice, listener, shared).run(&inbox))
            .ok();
        Self { commands, status, texts: AtomicU64::new(0), thread }
    }

    /// Gives the player what speaks, and which of its voices is to. Until then it can play nothing.
    /// Another one takes effect as a new voice does: the sentence being heard is spoken again. A reading
    /// that stands still because the last one can say nothing any more ([`SpeechError::Unavailable`]) goes on
    /// with it.
    pub fn set_engine(&self, engine: Arc<dyn SpeechEngine>, voice: String) {
        self.send(Command::Engine { engine, voice });
    }

    /// Makes these sentences the text. Whatever was playing stops, and playing begins at
    /// sentence `start` unless it is told another. Returns what the text is called in the
    /// reports about it.
    pub fn load(&self, lines: Vec<Line>, start: usize) -> TextId {
        let text = TextId(self.texts.fetch_add(1, Ordering::Relaxed) + 1);
        self.send(Command::Load { text, lines, start });
        text
    }

    /// From the sentence being heard on, which is spoken again in the new voice.
    pub fn set_voice(&self, voice: String) {
        self.send(Command::Voice(voice));
    }

    /// Normal until this is called. It takes effect as a new voice does: the sentence being
    /// heard is spoken again.
    pub fn set_speed(&self, speed: Speed) {
        self.send(Command::Speed(speed));
    }

    /// The engine says some sentences otherwise now, those of which `is_other` says so. If one of
    /// them is heard or has been made ready, it takes effect as a new voice does.
    pub fn say_anew(&self, is_other: impl Fn(&str) -> bool + Send + 'static) {
        self.send(Command::SayAnew(Box::new(is_other)));
    }

    /// Plays from `sentence`, or carries on from where it was when none is given.
    pub fn play(&self, sentence: Option<usize>) {
        self.send(Command::Play(sentence));
    }

    /// After a pause longer than half a minute the speakers have been given back, and
    /// playing carries on from the beginning of the sentence that was being heard.
    pub fn pause(&self) {
        self.send(Command::Pause);
    }

    /// Plays a recording, which needs no engine. A text that is being read is paused, and
    /// does not go on by itself afterwards: its sentence is said again when it is played. A
    /// recording that sounds already is replaced. Returns when this one sounds, or with the
    /// reason why it does not.
    pub fn sample(&self, name: String, sound: Sound) -> Result<(), Problem> {
        let (begun, answer) = channel();
        self.send(Command::Sample { name, sound, begun });
        answer.recv().unwrap_or_else(|_| Err(Problem::Speech("the player has ended".to_string())))
    }

    /// Does nothing when no recording sounds. Playing the text stops one too.
    pub fn stop_sample(&self) {
        self.send(Command::StopSample);
    }

    /// Has the reading pause by itself, or not any more. In the last minute of a timer the
    /// voice gets quieter. It stays set through a pause, a jump and another text, until it has
    /// done its work: the reading is then paused at the sentence that would have come next.
    pub fn set_sleep(&self, sleep: Option<Sleep>) {
        self.send(Command::Sleep(sleep));
    }

    /// How long without sound until the speakers are given back, where half a minute is
    /// not what is wanted.
    pub fn rest_after(&self, quiet: Duration) {
        self.send(Command::RestAfter(quiet));
    }

    /// How long it waits for another engine when the one it has can say nothing any more, where twenty
    /// seconds are not what is wanted.
    pub fn another_engine_within(&self, time: Duration) {
        self.send(Command::AnotherEngineWithin(time));
    }

    pub fn status(&self) -> Status {
        self.status.lock().map_or(Status::Idle, |status| status.clone())
    }

    fn send(&self, command: Command) {
        // The thread is gone only if it panicked; there is then nothing to play with.
        let _ = self.commands.send(command);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.send(Command::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Worker<O, L> {
    open: O,
    listener: L,
    shared: Arc<Mutex<Status>>,
    status: Status,

    engine: Option<Arc<dyn SpeechEngine>>,
    text: TextId,
    lines: Vec<Line>,
    texts: Arc<[Sentence]>,
    voice: String,
    speed: Speed,

    output: Option<Box<dyn Output>>,
    /// The sentences given to the output and not finished. The first is being heard; the last
    /// may not be whole yet.
    sounding: VecDeque<Sounding>,
    narration: Option<Narration>,
    /// Narrations that were stopped. They end by themselves in a moment, and nobody waits for
    /// that before the player ends.
    stopped: Vec<Narration>,
    /// The next piece, spoken, until it is given to the output. Before a sleep it is not.
    next: Option<(usize, Piece)>,
    /// The narration has handed over its last sentence.
    exhausted: bool,
    /// The engine can say nothing any more, from the sentence after those that were made; and since when
    /// the listener has waited for another one.
    lacking: Option<(Problem, Option<Instant>)>,
    /// The sentence being heard, or the next one when none is.
    at: usize,
    /// The listener wants the text read. Never true while a recording sounds.
    wanted: bool,
    /// The recording that sounds. The output then has nothing else in it.
    sample: Option<String>,
    failures: usize,
    sleep: Option<Countdown>,
    /// The last word on the sleep timer that the listener was told.
    sleep_told: Option<SleepTimer>,
    /// The chapter of the sentence that is heard, or that was when the next one is waited for.
    chapter: usize,
    /// How loud the output was last told to be.
    volume: f32,
    rest_after: Duration,
    another_engine_within: Duration,
    /// Since when no sound has been wanted while the speakers were held.
    quiet_since: Option<Instant>,
}

impl<O, L> Worker<O, L>
where
    O: Fn() -> Result<Box<dyn Output>, OutputError>,
    L: Fn(Report<'_>),
{
    fn new(open: O, voice: String, listener: L, shared: Arc<Mutex<Status>>) -> Self {
        Self {
            open,
            listener,
            shared,
            status: Status::Idle,
            engine: None,
            text: TextId(0),
            lines: Vec::new(),
            texts: Arc::from([]),
            voice,
            speed: Speed::NORMAL,
            output: None,
            sounding: VecDeque::new(),
            narration: None,
            stopped: Vec::new(),
            next: None,
            exhausted: false,
            lacking: None,
            at: 0,
            wanted: false,
            sample: None,
            failures: 0,
            sleep: None,
            sleep_told: None,
            chapter: 0,
            volume: 1.0,
            rest_after: REST_AFTER,
            another_engine_within: ANOTHER_ENGINE_WITHIN,
            quiet_since: None,
        }
    }

    fn run(mut self, inbox: &Receiver<Command>) {
        loop {
            match inbox.recv_timeout(LOOK_EVERY) {
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(command) => {
                    // What has ended since the last look comes first: a command is about the
                    // sentence that is being heard now.
                    self.look();
                    self.obey(command);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.look();
            self.look_at_sample();
            self.rest();
            self.tell_sleep();
        }
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::Quit => {}
            Command::RestAfter(quiet) => self.rest_after = quiet,
            Command::AnotherEngineWithin(time) => self.another_engine_within = time,
            Command::Engine { engine, voice } => {
                self.engine = Some(engine);
                self.voice = voice;
                self.speak_anew();
            }
            Command::Load { text, lines, start } => {
                self.forget_sounds();
                self.text = text;
                let sentence = |line: &Line| Sentence { text: line.text.clone(), goes_on: line.goes_on };
                self.texts = lines.iter().map(sentence).collect();
                self.at = start.min(lines.len().saturating_sub(1));
                self.lines = lines;
                self.wanted = false;
                self.set(Status::Idle);
            }
            Command::Voice(voice) => {
                if voice != self.voice {
                    self.voice = voice;
                    self.speak_anew();
                }
            }
            Command::Speed(speed) => {
                if speed != self.speed {
                    self.speed = speed;
                    self.speak_anew();
                }
            }
            Command::SayAnew(is_other) => {
                let begun = self.narration.as_ref().and_then(Narration::begun);
                let given = self.sounding.back().map(|sounding| sounding.sentence());
                let made = begun.max(given).and_then(|last| self.texts.get(self.at..=last));
                if made.is_some_and(|texts| texts.iter().any(|sentence| is_other(&sentence.text))) {
                    self.speak_anew();
                }
            }
            Command::Play(Some(sentence)) => {
                if sentence < self.lines.len() {
                    self.forget_sounds();
                    self.at = sentence;
                    self.start();
                }
            }
            Command::Play(None) => match self.status {
                Status::Playing(_) | Status::Preparing { .. } => {}
                Status::Paused(_) => {
                    self.start();
                    if self.sounds() {
                        self.say_what_is_heard();
                    }
                }
                Status::Finished => {
                    self.forget_sounds();
                    self.at = 0;
                    self.start();
                }
                Status::Idle | Status::Failed { .. } => self.start(),
            },
            Command::Pause => self.pause(),
            Command::Sample { name, sound, begun } => {
                // Whoever asked may have stopped waiting.
                let _ = begun.send(self.play_sample(name, sound));
            }
            Command::StopSample => self.stop_sample(),
            Command::Sleep(sleep) => {
                let position_ms = self.position_ms();
                self.sleep = sleep.map(|sleep| Countdown::new(sleep, position_ms));
            }
        }
    }

    fn pause(&mut self) {
        if !self.wanted {
            return;
        }
        self.wanted = false;
        if let Some(output) = self.output.as_mut() {
            output.pause();
        }
        let paused = self.heard().unwrap_or_else(|| self.nothing_heard_yet());
        self.set(Status::Paused(paused));
    }

    fn play_sample(&mut self, name: String, sound: Sound) -> Result<(), Problem> {
        self.pause();
        self.stop_sample();
        self.have_output()?;
        // What was in the output is lost with this, and what is ready behind it comes after
        // it: the text begins again at the sentence it was at.
        self.forget_sounds();
        self.sample = Some(name);
        self.set_volume();
        if let Some(output) = self.output.as_mut() {
            output.resume();
            output.append(sound.samples, sound.sample_rate);
        }
        (self.listener)(Report::Sample(self.sample.as_deref()));
        Ok(())
    }

    fn stop_sample(&mut self) {
        if self.sample.take().is_some() {
            if let Some(output) = self.output.as_mut() {
                output.clear();
            }
            (self.listener)(Report::Sample(None));
        }
    }

    /// Notices that the recording is over, or that the speakers have gone.
    fn look_at_sample(&mut self) {
        if self.sample.is_none() {
            return;
        }
        let over = self.output.as_mut().is_none_or(|output| !output.healthy() || output.waiting() == 0);
        if over {
            self.stop_sample();
        }
    }

    /// What was made ready is not what is wanted any more: from the sentence being heard on,
    /// all of it is spoken again.
    fn speak_anew(&mut self) {
        self.forget_sounds();
        if matches!(self.status, Status::Paused(_)) {
            self.set(Status::Paused(self.nothing_heard_yet()));
        }
    }

    fn start(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        self.stop_sample();
        self.wanted = true;
        self.failures = 0;
        self.lacking = None;
        self.chapter = self.chapter_of(self.at);
        // It was paused when the listener paused, and stays so through a jump or a new text.
        if let Some(output) = self.output.as_mut() {
            output.resume();
        }
        // Said before the first look: a try that fails as the last one did is then still a
        // change, and whoever asked sees that the asking was heard.
        if !self.sounds() {
            self.set(Status::Preparing { sentence: self.at });
        }
    }

    /// One look at the output: what has finished, what can be given to it next.
    fn look(&mut self) {
        if !self.wanted {
            return;
        }
        let Some(engine) = self.engine.clone() else {
            return self.fail(Problem::NotReady);
        };
        if let Err(problem) = self.have_output() {
            return self.fail(problem);
        }
        let Some(output) = self.output.as_mut() else { return };

        let sounds: usize = self.sounding.iter().map(Sounding::sounds).sum();
        let mut ended = sounds.saturating_sub(output.waiting());
        if let Some(heard) = self.sounding.front_mut() {
            ended -= heard.pass(ended);
        }
        // Several short sentences can end between two looks, and each is reported all the same:
        // whoever listens follows the voice by these reports.
        while let Some(finished) = self.sounding.pop_front_if(|heard| heard.is_over()) {
            self.at = finished.sentence() + 1;
            if let Some(sleep) = self.sleep.as_mut() {
                sleep.sentence_ended(finished.duration_ms());
            }
            if let Some(next) = self.sounding.front_mut() {
                ended -= next.pass(ended);
                self.at = next.sentence();
                // It was given to the output before anybody knew. What is heard of it until
                // now is the silence it begins with.
                if self.sleeps_before(self.at, 0) {
                    self.forget_sounds();
                    return self.fall_asleep();
                }
                self.say_what_is_heard();
            }
        }

        // Before anything is given to it, which would begin as loud as the last one was.
        self.set_volume();

        if self.narration.is_none() && !self.exhausted && self.lacking.is_none() {
            let first = self.sounding.back().map_or(self.at, |last| last.sentence() + 1);
            self.narration = Some(Narration::start(
                engine,
                self.texts.clone(),
                first,
                self.voice.clone(),
                self.speed,
                AHEAD,
            ));
        }
        while self.sounding.iter().map(Sounding::sounds).sum::<usize>() < SOUNDS_IN_OUTPUT {
            if let Some((sentence, piece)) = self.next.take() {
                let begins = !self.sounding.back().is_some_and(|last| last.goes_on_with(sentence));
                let before_ms = self.sounding.iter().map(|sound| u64::from(sound.duration_ms())).sum();
                if begins && self.sleeps_before(sentence, before_ms) {
                    self.next = Some((sentence, piece));
                    break;
                }
                self.give(sentence, piece);
                continue;
            }
            let Some(narration) = &self.narration else { break };
            match narration.next(Duration::ZERO) {
                Next::NotYet => break,
                Next::Finished => {
                    self.narration = None;
                    self.exhausted = true;
                    self.leave_out_the_rest();
                }
                Next::Ready(prepared) => match prepared.result {
                    // Nothing in it can be said.
                    Ok(piece) if piece.utterance.samples.is_empty() => {
                        if piece.rest_ms.is_none() {
                            self.leave_out_the_rest();
                        }
                    }
                    Ok(piece) => {
                        if piece.rest_ms.is_none() {
                            self.failures = 0;
                        }
                        self.next = Some((prepared.sentence, piece));
                    }
                    Err(SpeechError::Unavailable { lacks, reason: detail }) => {
                        self.narration = None;
                        self.lacking = Some((Problem::Unavailable { lacks, detail }, None));
                        self.leave_out_the_rest();
                    }
                    Err(error) => {
                        self.failures += 1;
                        if self.failures >= FAILURES_IN_A_ROW {
                            self.at = prepared.sentence;
                            return self.fail(Problem::Speech(error.to_string()));
                        }
                        self.leave_out_the_rest();
                    }
                },
            }
        }
        self.note_unheard();

        if let Some(heard) = self.sounding.front() {
            // With no sound left of it, it is over at the next look, or the rest of it is late.
            if heard.sounds() == 0 && !heard.is_over() {
                self.set(Status::Preparing { sentence: self.at });
            }
        } else if let Some((sentence, _)) = self.next {
            // Only a sleep keeps it from being given.
            self.at = sentence;
            self.fall_asleep();
        } else if self.exhausted {
            self.wanted = false;
            self.set(Status::Finished);
            self.sleep = self.sleep.take().filter(Countdown::outlasts_the_text);
        } else if self.at < self.lines.len() && self.sleeps_before(self.at, 0) {
            // The time was over in the last sentence, and the next one is not ready.
            self.fall_asleep();
        } else {
            if let Some((problem, since)) = &mut self.lacking
                && since.get_or_insert_with(Instant::now).elapsed() >= self.another_engine_within
            {
                let problem = problem.clone();
                return self.fail(problem);
            }
            self.set(Status::Preparing { sentence: self.at });
        }
    }

    /// Nothing more comes of the sentence that was given last, whether or not it was whole. It has its
    /// silence all the same.
    fn leave_out_the_rest(&mut self) {
        let Some(last) = self.sounding.back().filter(|last| !last.is_whole()) else { return };
        let pause_ms = self.pause_after_ms(last.sentence());
        let silence = self.sounding.back_mut().and_then(|last| last.end(pause_ms));
        if let (Some((samples, sample_rate)), Some(output)) = (silence, self.output.as_mut()) {
            output.append(samples, sample_rate);
        }
        if self.sounding.len() == 1 && self.sounds() {
            self.say_what_is_heard();
        }
    }

    /// How long it is quiet after a sentence, at the speed of now.
    fn pause_after_ms(&self, sentence: usize) -> u32 {
        self.speed.shorten(self.lines.get(sentence).map_or(0, |line| line.pause_after_ms))
    }

    /// Tells the narration how much time it has.
    fn note_unheard(&mut self) {
        let given: u64 = self.sounding.iter().map(|sound| u64::from(sound.given_ms())).sum();
        let next = self.next.as_ref().map_or(0, |(_, piece)| u64::from(piece.utterance.duration_ms()));
        let unheard_ms = (given + next).saturating_sub(u64::from(self.position_ms()));
        if let Some(narration) = &self.narration {
            narration.note_unheard(Duration::from_millis(unheard_ms));
        }
    }

    /// Whether something of the text sounds, or does when the pause is over. It does not while
    /// the rest of a sentence is waited for.
    fn sounds(&self) -> bool {
        self.sounding.front().is_some_and(|heard| heard.sounds() > 0)
    }

    /// The sentence that is being heard, with where the voice is in it.
    fn heard(&mut self) -> Option<Spoken> {
        let position_ms = self.position_ms();
        self.sounding.front().map(|heard| heard.at(position_ms))
    }

    fn say_what_is_heard(&mut self) {
        if let Some(heard) = self.heard() {
            self.set(Status::Playing(heard));
        }
    }

    /// Whether the reading is to pause where this sentence would begin, which is when
    /// `before_ms` more have been heard than when the sentence began that is heard now.
    fn sleeps_before(&self, sentence: usize, before_ms: u64) -> bool {
        self.sleep.as_ref().is_some_and(|sleep| {
            sleep.is_over_after(before_ms)
                || (sleep.ends_with_chapter() && self.chapter_of(sentence) != self.chapter)
        })
    }

    /// The timer has done its work: a pause at the sentence that comes next.
    fn fall_asleep(&mut self) {
        self.sleep = None;
        self.wanted = false;
        self.set(Status::Paused(self.nothing_heard_yet()));
    }

    /// Tells how many minutes are left when that has changed.
    fn tell_sleep(&mut self) {
        let position_ms = self.position_ms();
        let timer = self.sleep.as_ref().map(|sleep| sleep.timer(position_ms));
        if timer != self.sleep_told {
            self.sleep_told = timer;
            (self.listener)(Report::Sleep(timer));
        }
    }

    /// Makes the output as loud as it is to be now: a recording is as loud as it is, and the
    /// text by the sleep timer.
    fn set_volume(&mut self) {
        let position_ms = self.position_ms();
        let wanted = match &self.sleep {
            Some(sleep) if self.sample.is_none() => sleep.volume(position_ms),
            _ => 1.0,
        };
        // Nobody hears a jump where nothing sounds.
        let volume = if self.sounds() { wanted.min(self.volume * LOUDER_BY) } else { wanted };
        if let Some(output) = self.output.as_mut()
            && volume != self.volume
        {
            output.set_volume(volume);
            self.volume = volume;
        }
    }

    /// How far into the sentence being heard the voice is, and 0 when none is heard.
    fn position_ms(&mut self) -> u32 {
        match (self.output.as_mut(), self.sounding.front()) {
            (Some(output), Some(heard)) => heard.position_ms(output.position()),
            _ => 0,
        }
    }

    fn chapter_of(&self, sentence: usize) -> usize {
        self.lines.get(sentence).map_or(self.chapter, |line| line.chapter)
    }

    /// Opens the speakers when there are none, or when those there were have gone.
    fn have_output(&mut self) -> Result<(), Problem> {
        if self.output.as_ref().is_some_and(|output| !output.healthy()) {
            self.output = None;
            self.forget_sounds();
        }
        if self.output.is_none() {
            let output = (self.open)().map_err(|error| Problem::NoSpeakers(error.to_string()))?;
            self.output = Some(output);
            self.volume = 1.0;
        }
        Ok(())
    }

    /// Gives the speakers back once nothing has been wanted of them for a while. What was
    /// made ready goes with them: a sentence that was paused starts again at its beginning.
    fn rest(&mut self) {
        if self.wanted || self.sample.is_some() || self.output.is_none() {
            self.quiet_since = None;
            return;
        }
        let since = *self.quiet_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= self.rest_after {
            self.forget_sounds();
            self.output = None;
            self.quiet_since = None;
        }
    }

    /// Gives a piece to the output, and after the last one of its sentence the silence that
    /// follows it.
    fn give(&mut self, sentence: usize, piece: Piece) {
        let pause_ms = self.pause_after_ms(sentence);
        let Some(output) = self.output.as_mut() else { return };
        let (samples, sample_rate) = match self.sounding.back_mut() {
            Some(last) if last.goes_on_with(sentence) => last.add(piece, pause_ms),
            _ => {
                let mut begun = Sounding::new(sentence);
                let sound = begun.add(piece, pause_ms);
                self.sounding.push_back(begun);
                sound
            }
        };
        output.append(samples, sample_rate);
        // It is the one that is heard: it begins, or more of it is known.
        if self.sounding.len() == 1 {
            self.at = sentence;
            self.say_what_is_heard();
        }
    }

    /// Throws away what was made ready, in the output and behind it. `at` stays. A recording
    /// is not of the text, and goes on.
    fn forget_sounds(&mut self) {
        let position_ms = self.position_ms();
        if let Some(sleep) = self.sleep.as_mut() {
            sleep.sentence_left(position_ms);
        }
        if let Some(output) = self.output.as_mut()
            && self.sample.is_none()
        {
            output.clear();
        }
        self.sounding.clear();
        self.next = None;
        self.exhausted = false;
        self.lacking = None;
        self.stopped.retain(|narration| !narration.has_ended());
        if let Some(narration) = self.narration.take() {
            narration.stop();
            self.stopped.push(narration);
        }
    }

    fn nothing_heard_yet(&self) -> Spoken {
        Spoken { sentence: self.at, position_ms: 0, duration_ms: 0, words: Vec::new() }
    }

    fn fail(&mut self, problem: Problem) {
        self.wanted = false;
        if matches!(problem, Problem::NoSpeakers(_)) {
            self.output = None;
        }
        self.forget_sounds();
        self.set(Status::Failed { sentence: self.at, problem });
    }

    fn set(&mut self, status: Status) {
        if let Status::Playing(heard) = &status {
            self.chapter = self.chapter_of(heard.sentence);
        }
        if status == self.status {
            return;
        }
        self.status = status;
        if let Ok(mut shared) = self.shared.lock() {
            *shared = self.status.clone();
        }
        (self.listener)(Report::Status(self.text, &self.status));
    }
}
