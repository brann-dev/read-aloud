//! Speaking through the helper.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use readaloud_core::speech::{Piece, Speaking, SpeechError, Stop, Utterance};
use readaloud_helper::protocol::{Ask, Card, EngineKind, Failure, Frame, SAMPLE_RATE, Step, Tell, VoiceFrom};

use crate::feeding;
use crate::running::{Patience, Program, Running};

/// Why something was not spoken, or could not be made ready. After each of them the next try starts the
/// helper anew where that is needed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VoicesError {
    #[error("the program that speaks could not be started: {0}")]
    NotStarted(String),
    #[error("the program that speaks is of another version of the app (it speaks protocol {0})")]
    OtherVersion(u32),
    #[error("the program that speaks ended in the middle of its work ({how}). Its last words: {printed}")]
    Died { how: String, printed: String },
    #[error("the program that speaks said nothing for {seconds} seconds while it was {doing}, and was ended")]
    Silent { doing: &'static str, seconds: u64 },
    #[error("the program that speaks cannot be understood: {0}")]
    NotUnderstood(String),
    #[error("the voices could not do it: {reason}")]
    Failed { failure: Failure, reason: String },
    #[error("there is no voice named {0}")]
    UnknownVoice(String),
    #[error("no voice file has been opened")]
    NothingOpen,
    #[error("it was stopped")]
    Stopped,
}

impl From<VoicesError> for SpeechError {
    fn from(error: VoicesError) -> Self {
        match error {
            VoicesError::Stopped => Self::Stopped,
            VoicesError::UnknownVoice(voice) => Self::UnknownVoice(voice),
            other => Self::Model(other.to_string()),
        }
    }
}

/// A voice file, and what is to do its work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceFile {
    pub engine: EngineKind,
    /// Its name in [`Program::voices`].
    pub file: String,
    /// The number of a [`Card`], or nothing for the processor.
    pub card: Option<u32>,
}

/// A voice.
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    /// By what name it is asked for.
    pub id: String,
    pub from: VoiceSource,
}

/// Where a voice comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum VoiceSource {
    /// One that is in the voice file, by its name there. Ming has `UK_George`, `UK_Charlotte`, `US_Emma` and
    /// `US_James`; Qwen's files here have none.
    BuiltIn(String),
    /// Taken from a short recording.
    Recording {
        /// Mono, at [`SAMPLE_RATE`], six to fifteen seconds.
        samples: Vec<f32>,
        /// What is said in it, word for word.
        words: String,
    },
}

/// Told when something takes a while, and what it is. On the thread of whoever waits for it.
type OnStep = Box<dyn Fn(Step) + Send + Sync>;

/// Speaks with one voice file, one reading at a time.
///
/// The helper runs from the first time that something is asked of it until this is dropped. When it has
/// died, that is an error once, and it is started again, with its voice file open, for the next reading.
pub struct Speaker {
    program: Program,
    patience: Patience,
    on_step: OnStep,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    running: Option<Running>,
    opened: Option<Opened>,
    /// The highest number that a reading had. They go on when the helper is started again.
    last: u32,
    /// The reading that nobody wants any more, and since when. The helper may still be at it.
    leaving: Option<(u32, Instant)>,
}

struct Opened {
    file: VoiceFile,
    voices: HashMap<String, Voice>,
    /// What this run of the helper has ready of it.
    here: Here,
}

#[derive(Default)]
struct Here {
    open: bool,
    voices: HashSet<String>,
    /// What it was asked for and has not answered. Getting ready goes on when nobody waits for it any
    /// more: whoever comes next may want just that.
    asked: Option<Asked>,
}

enum Asked {
    Open,
    Voice(String),
}

impl Speaker {
    pub fn new(program: Program, patience: Patience, on_step: impl Fn(Step) + Send + Sync + 'static) -> Self {
        Self { program, patience, on_step: Box::new(on_step), state: Mutex::default() }
    }

    /// The helper's version, and what speaks in it.
    pub fn greeting(&self) -> Result<(String, Option<String>), VoicesError> {
        let mut state = self.state();
        self.tried(&mut state, |state| Ok(self.running(state)?.greeting.clone()))
    }

    /// The cards of this computer that the voices can be made on. None of them has to be quick enough.
    pub fn cards(&self) -> Result<Vec<Card>, VoicesError> {
        let mut state = self.state();
        self.settle(&mut state, None)?;
        self.tried(&mut state, |state| {
            self.running(state)?.ask(&Ask::Cards)?;
            loop {
                match self.told(state, self.patience.cards, "looking for cards", None)? {
                    Tell::Cards { cards } => return Ok(cards),
                    // It was at getting ready when it was asked, and had to end that first.
                    tell => self.note(state, tell)?,
                }
            }
        })
    }

    /// Opens a voice file in place of the one before, and gets the voice `first` ready, so that the first
    /// reading begins at once. It takes seconds, and the very first time on a computer half a minute.
    ///
    /// Asked to `stop`, it comes back at once. The helper goes on, for when the same is wanted again.
    pub fn open(
        &self,
        file: VoiceFile,
        voices: Vec<Voice>,
        first: &str,
        stop: &Stop,
    ) -> Result<(), VoicesError> {
        let mut state = self.state();
        let voices: HashMap<_, _> = voices.into_iter().map(|voice| (voice.id.clone(), voice)).collect();
        let same = |opened: &Opened| opened.file == file && opened.voices == voices;
        if !state.opened.as_ref().is_some_and(same) {
            // Another file: the helper would have to end what it is at, and gives the card's memory back
            // most surely by going. One that has only looked for cards can stay.
            if state.opened.is_some() {
                end(&mut state);
            }
            state.opened = Some(Opened { file, voices, here: Here::default() });
        }
        self.settle(&mut state, Some(stop))?;
        self.tried(&mut state, |state| self.make_ready(state, first, stop))
    }

    /// Whether this voice of this file could speak at once: the helper is there and has it ready.
    pub fn is_ready(&self, file: &str, voice: &str) -> bool {
        let state = &mut *self.state();
        let has_it = |opened: &Opened| {
            opened.file.file == file && opened.here.open && opened.here.voices.contains(voice)
        };
        state.opened.as_ref().is_some_and(has_it) && state.running.as_mut().is_some_and(Running::is_there)
    }

    /// Whether the helper is there, and with it the voice file in the card's memory.
    pub fn is_open(&self) -> bool {
        let state = &mut *self.state();
        state.opened.as_ref().is_some_and(|opened| opened.here.open)
            && state.running.as_mut().is_some_and(Running::is_there)
    }

    /// Has the helper end, which gives the card's memory back: it is free again when this returns. The next
    /// reading starts the helper again. Whoever reads now is waited for.
    pub fn close(&self) {
        let mut state = self.state();
        state.leaving = None;
        if let Some(running) = state.running.take() {
            running.end();
        }
    }

    /// Begins to speak a text of any length, whose numbers are written out.
    pub fn speak(&self, text: &str, voice: &str) -> Result<Reading<'_>, VoicesError> {
        self.begin(text, voice, None)
    }

    /// Begins to speak the whole text in one go, in this `take`: whoever asks has seen to its length.
    pub fn speak_in_one(&self, text: &str, voice: &str, take: u32) -> Result<Reading<'_>, VoicesError> {
        self.begin(text, voice, Some((0..text.len(), take)))
    }

    /// The same as [`speak`](Self::speak) in another `take`.
    pub fn speak_take(&self, text: &str, voice: &str, take: u32) -> Result<Reading<'_>, VoicesError> {
        let mut reading = self.speak(text, voice)?;
        if let Some(begin) = &mut reading.begin {
            begin.take = take;
        }
        Ok(reading)
    }

    /// Has another voice of the open file ready.
    pub fn prepare(&self, voice: &str, stop: &Stop) -> Result<(), VoicesError> {
        let mut state = self.state();
        self.settle(&mut state, Some(stop))?;
        self.tried(&mut state, |state| self.make_ready(state, voice, stop))
    }

    /// Begins to speak one piece of a text once more, by itself and in another way: `piece` is a
    /// [`Part::text`] of an earlier reading, and `take` counts from 1. (Take 0 is that of
    /// [`speak`](Self::speak): with Ming the same sound to the sample, with Qwen another one all the same.)
    /// For a piece that turned out not to have all of its words.
    pub fn speak_again(
        &self,
        text: &str,
        piece: Range<usize>,
        voice: &str,
        take: u32,
    ) -> Result<Reading<'_>, VoicesError> {
        self.begin(text, voice, Some((piece, take)))
    }

    fn begin(
        &self,
        text: &str,
        voice: &str,
        only: Option<(Range<usize>, u32)>,
    ) -> Result<Reading<'_>, VoicesError> {
        let state = self.state();
        let Some(opened) = &state.opened else { return Err(VoicesError::NothingOpen) };
        if !opened.voices.contains_key(voice) {
            return Err(VoicesError::UnknownVoice(voice.to_string()));
        }
        let (mut pieces, take) = match only {
            Some((piece, take)) => (vec![piece], take),
            None => (feeding::pieces(opened.file.engine, text), 0),
        };
        // A place that is not one of this text has nothing in it to say.
        pieces.retain(|piece| text.get(piece.clone()).is_some_and(|said| !said.trim().is_empty()));
        let said =
            pieces.iter().map(|piece| feeding::said(opened.file.engine, &text[piece.clone()])).collect();
        Ok(Reading {
            speaker: self,
            state,
            begin: Some(Begin { voice: voice.to_string(), pieces: said, take }),
            letters: pieces.iter().map(|piece| text[piece.clone()].chars().count()).sum(),
            id: 0,
            pieces,
            at: None,
            ended: false,
            samples: 0,
            told_the_end: false,
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does `work`, and ends the helper if it is of no more use after it.
    fn tried<T>(
        &self,
        state: &mut State,
        work: impl FnOnce(&mut State) -> Result<T, VoicesError>,
    ) -> Result<T, VoicesError> {
        let done = work(state);
        match &done {
            Ok(_)
            | Err(
                VoicesError::Failed { .. }
                | VoicesError::UnknownVoice(_)
                | VoicesError::NothingOpen
                | VoicesError::Stopped,
            ) => {}
            Err(
                VoicesError::NotStarted(_)
                | VoicesError::OtherVersion(_)
                | VoicesError::Died { .. }
                | VoicesError::Silent { .. }
                | VoicesError::NotUnderstood(_),
            ) => end(state),
        }
        done
    }

    /// The helper, started if it is not there.
    fn running<'a>(&self, state: &'a mut State) -> Result<&'a mut Running, VoicesError> {
        if state.running.is_none() {
            state.running = Some(Running::start(&self.program, &self.patience)?);
            // It has nothing open yet, whatever the one before it had.
            if let Some(opened) = &mut state.opened {
                opened.here = Here::default();
            }
        }
        state.running.as_mut().ok_or(VoicesError::NothingOpen)
    }

    /// Waits for the reading before to have been left off. A helper that does not, or that has died over it,
    /// is ended, and nobody is told: that reading was not wanted any more.
    fn settle(&self, state: &mut State, stop: Option<&Stop>) -> Result<(), VoicesError> {
        while let (Some((old, since)), Some(running)) = (state.leaving, &mut state.running) {
            let left = self.patience.stopping.saturating_sub(since.elapsed());
            match running.wait(left, "leaving off", stop) {
                Ok(Frame::Message(
                    Tell::Said { id } | Tell::Stopped { id } | Tell::Failed { id: Some(id), .. },
                )) if id == old => state.leaving = None,
                Ok(_) => {}
                Err(VoicesError::Stopped) => return Err(VoicesError::Stopped),
                Err(_) => end(state),
            }
        }
        state.leaving = None;
        Ok(())
    }

    /// The next message, which no reading is going on for. What takes a while is passed on.
    fn told(
        &self,
        state: &mut State,
        patience: Duration,
        doing: &'static str,
        stop: Option<&Stop>,
    ) -> Result<Tell, VoicesError> {
        loop {
            match self.running(state)?.wait(patience, doing, stop)? {
                Frame::Message(Tell::GettingReady { step }) => (self.on_step)(step),
                Frame::Message(tell) => return Ok(tell),
                Frame::Sound { .. } => return Err(out_of_turn()),
            }
        }
    }

    /// Notes the answer to what was asked last of what is needed to speak.
    fn note(&self, state: &mut State, tell: Tell) -> Result<(), VoicesError> {
        let Some(opened) = &mut state.opened else { return Err(out_of_turn()) };
        match (opened.here.asked.take(), tell) {
            (Some(Asked::Open), Tell::Open) => opened.here.open = true,
            (Some(Asked::Voice(asked)), Tell::Voice { name }) if name == asked => {
                opened.here.voices.insert(name);
            }
            (_, Tell::Failed { failure, reason, .. }) => return Err(VoicesError::Failed { failure, reason }),
            _ => return Err(out_of_turn()),
        }
        Ok(())
    }

    /// Has the helper there, with the file open and the voice ready.
    fn make_ready(&self, state: &mut State, voice: &str, stop: &Stop) -> Result<(), VoicesError> {
        self.running(state)?;
        loop {
            let (Some(opened), Some(running)) = (&mut state.opened, &state.running) else {
                return Err(VoicesError::NothingOpen);
            };
            let wanted =
                opened.voices.get(voice).ok_or_else(|| VoicesError::UnknownVoice(voice.to_string()))?;
            let (patience, doing) = match &opened.here {
                Here { asked: Some(Asked::Open), .. } => (self.patience.loading, "opening a voice file"),
                Here { asked: Some(Asked::Voice(_)), .. } => {
                    (self.patience.preparing, "getting a voice ready")
                }
                Here { open: false, .. } => {
                    let VoiceFile { engine, file, card } = opened.file.clone();
                    running.ask(&Ask::Open { engine, file, card })?;
                    opened.here.asked = Some(Asked::Open);
                    continue;
                }
                Here { voices, .. } if voices.contains(voice) => return Ok(()),
                Here { .. } => {
                    let name = voice.to_string();
                    match &wanted.from {
                        VoiceSource::BuiltIn(voice) => {
                            let from = VoiceFrom::BuiltIn { voice: voice.clone() };
                            running.ask(&Ask::Voice { name, from })?;
                        }
                        VoiceSource::Recording { samples, words } => {
                            let from = VoiceFrom::Recording { words: words.clone() };
                            running.ask(&Ask::Voice { name, from })?;
                            running.send_recording(samples)?;
                        }
                    }
                    opened.here.asked = Some(Asked::Voice(voice.to_string()));
                    continue;
                }
            };
            let tell = self.told(state, patience, doing, Some(stop))?;
            self.note(state, tell)?;
        }
    }
}

/// Has the helper gone, now.
fn end(state: &mut State) {
    if let Some(running) = state.running.take() {
        running.kill();
    }
    state.leaving = None;
}

fn out_of_turn() -> VoicesError {
    VoicesError::NotUnderstood("it told something that was not asked".to_string())
}

/// A stretch of sound, as it comes.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Which piece of the text it belongs to, as its place there in bytes.
    pub text: Range<usize>,
    /// Whether the piece begins with it, and whether it ends with it.
    pub begins: bool,
    pub ends: bool,
    /// Mono, at [`SAMPLE_RATE`]. Can be empty at the end of a piece.
    pub samples: Vec<f32>,
    /// With which sample of the whole reading it begins. A piece begins exactly where the one before ends.
    pub start: u64,
}

/// A text that is being spoken. Dropping it has the helper leave off.
///
/// Nobody else can have anything spoken as long as it is there.
pub struct Reading<'a> {
    speaker: &'a Speaker,
    state: MutexGuard<'a, State>,
    /// Until it has been asked for.
    begin: Option<Begin>,
    id: u32,
    pieces: Vec<Range<usize>>,
    /// How many letters all of them have.
    letters: usize,
    /// The piece that is being spoken, and whether anything of it was handed over.
    at: Option<(usize, bool)>,
    ended: bool,
    /// How much was handed over.
    samples: u64,
    /// For [`Speaking`]: whether it has said that this was the end.
    told_the_end: bool,
}

/// What to ask for.
struct Begin {
    voice: String,
    pieces: Vec<String>,
    take: u32,
}

impl Reading<'_> {
    /// Where the pieces of the text are that it is spoken in, in bytes.
    pub fn pieces(&self) -> &[Range<usize>] {
        &self.pieces
    }

    /// Waits for the next stretch of sound, and gives `None` when everything has been said. Asked to
    /// `stop`, it leaves off at once, and the helper as soon as it can.
    ///
    /// After an error nothing more is to be expected.
    pub fn next_part(&mut self, stop: &Stop) -> Result<Option<Part>, VoicesError> {
        if self.ended {
            return Ok(None);
        }
        let speaker = self.speaker;
        let part = self.part(stop);
        match &part {
            Ok(Some(_)) => {}
            Ok(None) => self.ended = true,
            // It was told to leave off, and stays. Before that it was at getting ready.
            Err(VoicesError::Stopped) if self.begin.is_none() => self.leave(),
            Err(error) => {
                self.ended = true;
                let error = error.clone();
                return speaker.tried(&mut self.state, |_| Err(error));
            }
        }
        part
    }

    fn part(&mut self, stop: &Stop) -> Result<Option<Part>, VoicesError> {
        let speaker = self.speaker;
        if let Some(Begin { voice, .. }) = &self.begin {
            if self.pieces.is_empty() {
                return Ok(None);
            }
            speaker.settle(&mut self.state, Some(stop))?;
            speaker.make_ready(&mut self.state, voice, stop)?;
            let Some(Begin { voice, pieces, take }) = self.begin.take() else { return Ok(None) };
            self.id = self.state.last.checked_add(1).ok_or_else(out_of_turn)?;
            self.state.last = self.id;
            speaker.running(&mut self.state)?.ask(&Ask::Speak { id: self.id, voice, pieces, take })?;
        }
        loop {
            match speaker.running(&mut self.state)?.wait(speaker.patience.sound, "speaking", Some(stop))? {
                Frame::Sound { id, samples } if id == self.id => return self.sound(samples, false).map(Some),
                Frame::Sound { .. } => return Err(out_of_turn()),
                Frame::Message(Tell::Said { id }) if id == self.id => return Ok(None),
                Frame::Message(tell) => {
                    if let Some(part) = self.told(tell)? {
                        return Ok(Some(part));
                    }
                }
            }
        }
    }

    /// `None` when there is more to wait for.
    fn told(&mut self, tell: Tell) -> Result<Option<Part>, VoicesError> {
        match tell {
            Tell::Piece { id, piece } if id == self.id => {
                let next = self.at.map_or(0, |(at, _)| at + 1);
                if piece as usize != next || next >= self.pieces.len() {
                    return Err(out_of_turn());
                }
                self.at = Some((next, false));
                Ok(None)
            }
            Tell::PieceEnd { id, .. } if id == self.id => self.sound(Vec::new(), true).map(Some),
            Tell::Failed { id: Some(id), failure, reason } if id == self.id => {
                Err(VoicesError::Failed { failure, reason })
            }
            _ => Err(out_of_turn()),
        }
    }

    fn sound(&mut self, samples: Vec<f32>, ends: bool) -> Result<Part, VoicesError> {
        let (at, begun) = self.at.ok_or_else(out_of_turn)?;
        self.at = Some((at, true));
        let start = self.samples;
        self.samples += samples.len() as u64;
        Ok(Part { text: self.pieces[at].clone(), begins: !begun, ends, samples, start })
    }

    /// Has the helper leave off, without waiting for it.
    fn leave(&mut self) {
        if !std::mem::replace(&mut self.ended, true) && self.begin.is_none() {
            let id = self.id;
            if let Some(running) = &self.state.running {
                // It is a few bytes that are always the same: they can be written.
                let _ = running.ask(&Ask::Stop { id });
                self.state.leaving = Some((id, Instant::now()));
            }
        }
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.leave();
    }
}

/// How long a letter of prose takes to say, about, to guess how much is still to come.
const LETTER_MS: usize = 60;
/// No less is handed over at a time, but for the end.
const SHORTEST_MS: u32 = 400;

/// For [`SpeechEngine::begin`](readaloud_core::speech::SpeechEngine::begin): the same, in the pieces that a
/// player asks for. The cuts are in the middle of one sound and cannot be heard. There are no words' times.
impl Speaking for Reading<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if self.told_the_end {
            return Ok(None);
        }
        let since = Instant::now();
        let mut utterance = Utterance::nothing(SAMPLE_RATE);
        while since.elapsed() < patience || utterance.duration_ms() < SHORTEST_MS {
            match self.next_part(stop)? {
                Some(part) => utterance.samples.extend(part.samples),
                None => {
                    // Whoever listens goes by this for the end, also when no sound came with it.
                    self.told_the_end = true;
                    return Ok(Some(Piece { utterance, rest_ms: None }));
                }
            }
        }
        Ok(Some(Piece { utterance, rest_ms: Some(self.rest_ms()) }))
    }
}

impl Reading<'_> {
    /// By the letters that there are and the sound that there has been.
    fn rest_ms(&self) -> u32 {
        let all = self.letters * LETTER_MS;
        let done = usize::try_from(self.samples * 1000 / u64::from(SAMPLE_RATE)).unwrap_or(usize::MAX);
        u32::try_from(all.saturating_sub(done)).unwrap_or(u32::MAX).max(1)
    }
}
