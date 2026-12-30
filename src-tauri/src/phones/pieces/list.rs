//! A document in one voice and at one speed: its pieces, and how the sound of one is made.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use bytes::Bytes;
use readaloud_core::speech::{
    SpeechEngine, SpeechError, Speed, Stop, rest_of_paragraph, speak_among_unless_stopped,
};
use readaloud_core::wav::{self, Sound};
use readaloud_player::Line;
use serde::Serialize;
use sha2::{Digest as _, Sha256};

use super::cut::cut;
use crate::contract::{Place, Problem, ProblemKind, Word};
use crate::opened::{self, Length, Opened};
use crate::phones::secret::hexadecimal;

/// What the page calls a piece. It says nothing, and leads nowhere after the app was closed.
pub type PieceId = String;

/// A sound shorter than this is made up to it with silence, except the last one: a chapter can
/// be nothing but its name. [`cut`] says what the length is for.
const SHORTEST_SOUND_MS: u32 = 5500;
/// Of what has nothing in it that could be said. A file without a sound may never end.
const NO_SOUND_MS: u32 = 250;

/// A piece as the page is told of it before it has been spoken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outline {
    pub id: PieceId,
    pub chapter: usize,
    /// Its first sentence, counted in the chapter, and how many there are.
    pub first: usize,
    pub count: usize,
    /// The sentences in it that begin a paragraph, counted in the chapter.
    pub paragraphs: Vec<usize>,
    /// A guess, at normal speed.
    pub estimated_ms: u32,
}

/// When everything in a piece is said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Times {
    pub duration_ms: u32,
    /// Every sentence of the piece, in their order.
    pub sentences: Vec<Said>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub start_ms: u32,
    /// With the silence that follows it. 0 for one that has no sound.
    pub duration_ms: u32,
    /// Counted from the start of the sentence.
    pub words: Vec<Word>,
}

/// A piece that has been spoken.
#[derive(Debug)]
pub struct Made {
    /// A whole WAV file.
    pub sound: Bytes,
    /// Or why there is none. The sound is a silence then, since a phone that is refused a
    /// sound may ask for it over and over.
    pub times: Result<Times, Problem>,
    /// The sample that each of its sentences begins with.
    starts: Vec<usize>,
}

impl Made {
    pub fn failed(problem: Problem) -> Self {
        let sound = Sound { samples: vec![0.0; 24_000 / 4], sample_rate: 24_000 };
        let sound = Bytes::from(wav::to_bytes(&sound).unwrap_or_default());
        Self { sound, times: Err(problem), starts: Vec::new() }
    }

    /// Whether another engine is needed for it: the one there is can say nothing.
    pub fn needs_another_engine(&self) -> bool {
        use ProblemKind::{CardBusy, CardTrouble, NoCard};
        self.times.as_ref().is_err_and(|problem| matches!(problem.kind, NoCard | CardBusy | CardTrouble))
    }

    /// The sound from a sentence on, counted in the piece, as a file of its own: a phone that
    /// had to go to a time in the whole one would let the wrong words be heard first.
    pub fn sound_from(&self, sentence: usize) -> Bytes {
        match self.starts.get(sentence) {
            None | Some(0) => self.sound.clone(),
            Some(start) => Bytes::from(wav::without_first(&self.sound, *start)),
        }
    }
}

struct Cut {
    outline: Outline,
    /// Counted through the whole document.
    sentences: Range<usize>,
    /// It has been spoken once, so that its sentences are kept.
    spoken: AtomicBool,
}

pub struct List {
    voice: String,
    speed: Speed,
    lines: Vec<Line>,
    cuts: Vec<Cut>,
    by_id: HashMap<PieceId, usize>,
}

impl List {
    /// `salt` makes the names of the pieces, so that nobody can guess one and none is the same
    /// as at the last start; and so does the `manner` in which their sentences are said.
    pub fn new(
        opened: &Opened,
        voice: &str,
        speed: Speed,
        salt: &str,
        manner: impl Fn(&str) -> String,
    ) -> Self {
        let lengths: Vec<Length> = opened.lengths().collect();
        let lines = opened.lines();
        let cuts: Vec<Cut> = (cut(&lengths).into_iter().enumerate())
            .map(|(number, sentences)| {
                let said: Vec<&str> =
                    lines[sentences.clone()].iter().map(|line| line.text.as_str()).collect();
                let manner = manner(&said.join("\n"));
                let name = format!("{salt} {} {voice} {speed} {number} {manner}", opened.id);
                let id = hexadecimal(&Sha256::digest(name)[..16]);
                let outline = outline(id, opened.place(sentences.start), &lengths, &sentences);
                Cut { outline, sentences, spoken: AtomicBool::new(false) }
            })
            .collect();
        let by_id = cuts.iter().enumerate().map(|(at, cut)| (cut.outline.id.clone(), at)).collect();
        Self { voice: voice.to_string(), speed, lines, cuts, by_id }
    }

    /// Whether it has the same pieces, said in the same way.
    pub fn is_like(&self, other: &Self) -> bool {
        self.by_id == other.by_id
    }

    pub fn outlines(&self) -> Vec<Outline> {
        self.cuts.iter().map(|cut| cut.outline.clone()).collect()
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub fn id(&self, at: usize) -> Option<&PieceId> {
        self.cuts.get(at).map(|cut| &cut.outline.id)
    }

    /// Whether there is such a piece and nobody has spoken it yet.
    pub fn is_unspoken(&self, at: usize) -> bool {
        self.cuts.get(at).is_some_and(|cut| !cut.spoken.load(Ordering::Relaxed))
    }

    pub fn note_spoken(&self, at: usize) {
        if let Some(cut) = self.cuts.get(at) {
            cut.spoken.store(true, Ordering::Relaxed);
        }
    }

    /// Speaks a piece. `None` when it was stopped, or when there is no such piece.
    pub fn make(&self, at: usize, engine: &dyn SpeechEngine, stop: &Stop) -> Option<Made> {
        let cut = self.cuts.get(at)?;
        let sample_rate = engine.sample_rate();
        let mut samples: Vec<f32> = Vec::new();
        let mut sentences = Vec::with_capacity(cut.sentences.len());
        let mut starts = Vec::with_capacity(cut.sentences.len());
        let mut failure = None;
        for (number, line) in cut.sentences.clone().zip(self.lines.get(cut.sentences.clone())?) {
            if stop.is_asked() {
                return None;
            }
            let start = samples.len();
            starts.push(start);
            let mut words = Vec::new();
            let next = rest_of_paragraph(&self.lines, number, |line| line.text.as_str(), |line| line.goes_on);
            let (voice, speed) = (&self.voice, self.speed);
            match speak_among_unless_stopped(engine, &line.text, &next, voice, speed, stop) {
                Err(SpeechError::Stopped) => return None,
                // As the player here does: what has no sound is passed over, with its silence.
                Ok(utterance) if utterance.samples.is_empty() => {}
                Ok(utterance) => {
                    words = opened::words(&line.text, &utterance.words);
                    samples.extend_from_slice(&utterance.samples);
                    silence(&mut samples, self.speed.shorten(line.pause_after_ms), sample_rate);
                }
                // It would be the same with every sentence after this one.
                Err(error @ SpeechError::Unavailable { .. }) => return Some(Made::failed((&error).into())),
                Err(error) => failure = failure.or(Some(error)),
            }
            let start_ms = length_ms(start, sample_rate);
            sentences.push(Said {
                start_ms,
                duration_ms: length_ms(samples.len(), sample_rate) - start_ms,
                words,
            });
        }
        let nothing = samples.is_empty();
        let is_last = at + 1 == self.cuts.len();
        let shortest = if is_last { NO_SOUND_MS } else { SHORTEST_SOUND_MS };
        let missing = shortest.saturating_sub(length_ms(samples.len(), sample_rate));
        if nothing || !is_last {
            silence(&mut samples, missing, sample_rate);
        }
        let duration_ms = length_ms(samples.len(), sample_rate);
        if let Some(error) = failure
            && nothing
        {
            return Some(Made::failed(Problem::other(error)));
        }
        Some(match wav::to_bytes(&Sound { samples, sample_rate }) {
            Ok(sound) => {
                Made { sound: Bytes::from(sound), times: Ok(Times { duration_ms, sentences }), starts }
            }
            Err(error) => Made::failed(Problem::other(error)),
        })
    }
}

fn outline(id: PieceId, first: Place, lengths: &[Length], sentences: &Range<usize>) -> Outline {
    let inside = &lengths[sentences.clone()];
    let begins_paragraph = |at: usize| {
        at == 0
            || (lengths[at - 1].chapter, lengths[at - 1].paragraph)
                != (lengths[at].chapter, lengths[at].paragraph)
    };
    Outline {
        id,
        chapter: first.chapter,
        first: first.sentence,
        count: inside.len(),
        paragraphs: (sentences.clone())
            .filter(|at| begins_paragraph(*at))
            .map(|at| first.sentence + at - sentences.start)
            .collect(),
        estimated_ms: inside.iter().fold(0, |sum, length| sum.saturating_add(length.estimated_ms)),
    }
}

fn silence(samples: &mut Vec<f32>, ms: u32, sample_rate: u32) {
    let count = usize::try_from(u64::from(ms) * u64::from(sample_rate) / 1000).unwrap_or(0);
    samples.resize(samples.len() + count, 0.0);
}

fn length_ms(samples: usize, sample_rate: u32) -> u32 {
    u32::try_from(samples as u64 * 1000 / u64::from(sample_rate.max(1))).unwrap_or(u32::MAX)
}
