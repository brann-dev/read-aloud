//! Playing a text aloud.
//!
//! A [`Player`] has a thread of its own. It takes sentences as they are made ready
//! (`readaloud_core::narrate`), gives them to an [`Output`] one ahead of the listener so
//! that there is no gap, and says through its listener where the voice is: which
//! sentence, and when each of its words is said.
//!
//! It also plays recordings of the voices, through the same output and never at the same
//! time ([`Player::sample`]), and can be told to pause by itself ([`Player::set_sleep`]).

pub mod output;
mod sleep;
mod speakers;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use readaloud_core::narrate::{Narration, Next};
use readaloud_core::speech::{SpeechEngine, Speed, Utterance, WordTiming};
use readaloud_core::wav::Sound;

pub use output::{Output, OutputError, Silent};
use sleep::Countdown;
pub use sleep::{Sleep, SleepTimer};
pub use speakers::Speakers;

/// How often the player looks at the output. A sentence is noticed to have begun at most
/// this long after it did.
const LOOK_EVERY: Duration = Duration::from_millis(15);
/// Sounds kept in the output: the one being heard and the next, so they join without a gap.
const SOUNDS_IN_OUTPUT: usize = 2;
/// Sentences kept ready beyond those.
const SENTENCES_AHEAD: usize = 3;
/// The speakers are given back after this long without sound: a stream that is open keeps
/// a computer that was left alone from going to sleep, also while it plays nothing.
const REST_AFTER: Duration = Duration::from_secs(30);
/// After this many sentences in a row that could not be spoken, something is wrong with
/// more than a sentence, and the player stops and says so.
const FAILURES_IN_A_ROW: usize = 3;
/// How much louder the voice gets with every look when it is to be louder again. From the
/// quietest to its full loudness it takes a quarter of a second: at once, it would crack.
const LOUDER_BY: f32 = 1.25;

/// Which of the texts it was given the player speaks of. What it reports about one text can
/// arrive after another was loaded, and this tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextId(u64);

/// One sentence to say, and the silence to leave after it at normal speed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub pause_after_ms: u32,
    /// Which chapter of the text it is in, by any number that is another one for the next.
    pub chapter: usize,
}

/// A sentence that is being heard, or was when the player was paused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spoken {
    pub sentence: usize,
    /// How far into it the voice was when this was reported.
    pub position_ms: u32,
    pub duration_ms: u32,
    /// Each word's place in the sentence's text, in bytes, and when it is said.
    pub words: Vec<WordTiming>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Nothing has been asked for yet.
    Idle,
    /// The listener is waiting for this sentence to be made ready.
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
}

enum Command {
    Engine(Arc<dyn SpeechEngine>),
    Load { text: TextId, lines: Vec<Line>, start: usize },
    Voice(String),
    Speed(Speed),
    Play(Option<usize>),
    Pause,
    Sample { name: String, sound: Sound, begun: Sender<Result<(), Problem>> },
    StopSample,
    Sleep(Option<Sleep>),
    RestAfter(Duration),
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

    /// Gives the player the voice to speak with. Until then it can play nothing.
    pub fn set_engine(&self, engine: Arc<dyn SpeechEngine>) {
        self.send(Command::Engine(engine));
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
    texts: Arc<[String]>,
    voice: String,
    speed: Speed,

    output: Option<Box<dyn Output>>,
    /// The sentences given to the output and not finished. The first is being heard.
    sounding: VecDeque<Spoken>,
    narration: Option<Narration>,
    /// A narration that was given up for a recording. Ending one waits until the sentence it
    /// is at has been spoken, which the recording must not: it is ended when sound of the
    /// text is wanted next.
    given_up: Option<Narration>,
    /// The next sentence, spoken, until it is given to the output. Before a sleep it is not.
    next: Option<(usize, Utterance)>,
    /// The narration has handed over its last sentence.
    exhausted: bool,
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
            given_up: None,
            next: None,
            exhausted: false,
            at: 0,
            wanted: false,
            sample: None,
            failures: 0,
            sleep: None,
            sleep_told: None,
            chapter: 0,
            volume: 1.0,
            rest_after: REST_AFTER,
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
            Command::Engine(engine) => {
                self.engine = Some(engine);
                self.forget_sounds();
            }
            Command::Load { text, lines, start } => {
                self.forget_sounds();
                self.text = text;
                self.texts = lines.iter().map(|line| line.text.clone()).collect();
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
                    if let (Some(output), Some(heard)) = (self.output.as_mut(), self.sounding.front()) {
                        let heard = Spoken { position_ms: position_ms(output.as_mut()), ..heard.clone() };
                        self.set(Status::Playing(heard));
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
        let paused = match (self.output.as_mut(), self.sounding.front()) {
            (Some(output), Some(heard)) => {
                output.pause();
                Spoken { position_ms: position_ms(output.as_mut()), ..heard.clone() }
            }
            _ => self.nothing_heard_yet(),
        };
        self.set(Status::Paused(paused));
    }

    fn play_sample(&mut self, name: String, sound: Sound) -> Result<(), Problem> {
        self.pause();
        self.stop_sample();
        self.have_output()?;
        // What was in the output is lost with this, and what is ready behind it comes after
        // it: the text begins again at the sentence it was at.
        self.give_up_narration();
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
        self.given_up = None;
        self.wanted = true;
        self.failures = 0;
        self.chapter = self.chapter_of(self.at);
        // It was paused when the listener paused, and stays so through a jump or a new text.
        if let Some(output) = self.output.as_mut() {
            output.resume();
        }
        // Said before the first look: a try that fails as the last one did is then still a
        // change, and whoever asked sees that the asking was heard.
        if self.sounding.is_empty() {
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

        // Several short sentences can end between two looks, and each is reported all the same:
        // whoever listens follows the voice by these reports.
        let waiting = output.waiting();
        let position_ms = position_ms(output.as_mut());
        while self.sounding.len() > waiting {
            let Some(finished) = self.sounding.pop_front() else { break };
            self.at = finished.sentence + 1;
            if let Some(sleep) = self.sleep.as_mut() {
                sleep.sentence_ended(finished.duration_ms);
            }
            if let Some(next) = self.sounding.front() {
                self.at = next.sentence;
                // It was given to the output before anybody knew. What is heard of it until
                // now is the silence it begins with.
                if self.sleeps_before(next.sentence, 0) {
                    self.give_up_narration();
                    self.forget_sounds();
                    return self.fall_asleep();
                }
                let over = self.sounding.len() > waiting;
                let position_ms = if over { next.duration_ms } else { position_ms };
                self.set(Status::Playing(Spoken { position_ms, ..next.clone() }));
            }
        }

        // Before anything is given to it, which would begin as loud as the last one was.
        self.set_volume();

        if self.narration.is_none() && !self.exhausted {
            let first = self.sounding.back().map_or(self.at, |last| last.sentence + 1);
            self.narration = Some(Narration::start(
                engine,
                self.texts.clone(),
                first,
                self.voice.clone(),
                self.speed,
                SENTENCES_AHEAD,
            ));
        }
        while self.sounding.len() < SOUNDS_IN_OUTPUT {
            if let Some((sentence, utterance)) = self.next.take() {
                let before_ms = self.sounding.iter().map(|sound| u64::from(sound.duration_ms)).sum();
                if self.sleeps_before(sentence, before_ms) {
                    self.next = Some((sentence, utterance));
                    break;
                }
                self.give(sentence, utterance);
                continue;
            }
            let Some(narration) = &self.narration else { break };
            match narration.next(Duration::ZERO) {
                Next::NotYet => break,
                Next::Finished => {
                    self.narration = None;
                    self.exhausted = true;
                }
                Next::Ready(prepared) => match prepared.result {
                    Ok(utterance) if utterance.samples.is_empty() => {}
                    Ok(utterance) => {
                        self.failures = 0;
                        self.next = Some((prepared.sentence, utterance));
                    }
                    Err(error) => {
                        self.failures += 1;
                        if self.failures >= FAILURES_IN_A_ROW {
                            self.at = prepared.sentence;
                            return self.fail(Problem::Speech(error.to_string()));
                        }
                    }
                },
            }
        }

        if self.sounding.is_empty() {
            if let Some((sentence, _)) = self.next {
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
                self.set(Status::Preparing { sentence: self.at });
            }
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
        let volume = if self.sounding.is_empty() { wanted } else { wanted.min(self.volume * LOUDER_BY) };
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
            // Between two sounds the output may still tell of the one before.
            (Some(output), Some(heard)) => position_ms(output.as_mut()).min(heard.duration_ms),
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

    /// Gives one spoken sentence to the output, with the silence that follows it.
    fn give(&mut self, sentence: usize, utterance: Utterance) {
        let Some(output) = self.output.as_mut() else { return };
        let pause_ms = self.lines.get(sentence).map_or(0, |line| line.pause_after_ms);
        let Utterance { mut samples, sample_rate, words, .. } = utterance;
        let silence = u64::from(self.speed.shorten(pause_ms)) * u64::from(sample_rate) / 1000;
        samples.resize(samples.len() + usize::try_from(silence).unwrap_or(0), 0.0);
        let duration_ms =
            u32::try_from(samples.len() as u64 * 1000 / u64::from(sample_rate.max(1))).unwrap_or(u32::MAX);
        output.append(samples, sample_rate);

        let spoken = Spoken { sentence, position_ms: 0, duration_ms, words };
        let heard_now = self.sounding.is_empty();
        self.sounding.push_back(spoken.clone());
        if heard_now {
            self.at = sentence;
            self.set(Status::Playing(spoken));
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
        self.narration = None;
        self.exhausted = false;
    }

    /// Before the sounds are forgotten where that must not wait.
    fn give_up_narration(&mut self) {
        self.given_up = self.narration.take().or(self.given_up.take());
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

fn position_ms(output: &mut dyn Output) -> u32 {
    u32::try_from(output.position().as_millis()).unwrap_or(u32::MAX)
}
