//! A sentence in, audio and the time of every word out.
//!
//! [`SpeechEngine`] is all the rest of the program knows about a speech model. Kokoro is
//! the one implementation so far ([`kokoro::Kokoro`]).

pub mod kokoro;

use std::ops::Range;

use serde::Serialize;

use crate::runtime::RuntimeError;

/// A model that speaks.
pub trait SpeechEngine: Send + Sync {
    /// Names the model and its version, for example `kokoro-82m-v1.0-q8`. Audio made by
    /// one id is never reused for another.
    fn id(&self) -> &str;

    /// Samples per second of the audio it makes.
    fn sample_rate(&self) -> u32;

    /// The voices that can be used now, in the order to offer them.
    fn voices(&self) -> &[Voice];

    /// Speaks one sentence. `voice` is a [`Voice::id`]. A text with nothing to say in it
    /// (only punctuation, say) gives an utterance with no samples, not an error.
    fn speak(&self, text: &str, voice: &str) -> Result<Utterance, SpeechError>;
}

/// A voice of a speech engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voice {
    /// What the engine calls it, for example `af_heart`.
    pub id: String,
    /// What people see, for example `Heart`.
    pub name: String,
    pub accent: Accent,
    pub speaker: Speaker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    American,
    British,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    Woman,
    Man,
}

/// One spoken sentence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Utterance {
    /// Mono audio, each sample from -1 to 1.
    #[serde(skip)]
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    /// When each word is spoken, in the order they are spoken.
    pub words: Vec<WordTiming>,
    /// Words that were left out because no pronunciation was found for them.
    pub skipped: Vec<String>,
}

impl Utterance {
    /// How long the audio is, in milliseconds.
    pub fn duration_ms(&self) -> u32 {
        samples_to_ms(self.samples.len(), self.sample_rate)
    }
}

/// When one word of the text is spoken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WordTiming {
    /// The word's place in the text that was given to [`SpeechEngine::speak`], in bytes.
    pub text: Range<usize>,
    /// Milliseconds from the start of the utterance.
    pub start_ms: u32,
    pub end_ms: u32,
}

/// Why a sentence could not be spoken.
#[derive(Debug, thiserror::Error)]
pub enum SpeechError {
    #[error("there is no voice named {0}")]
    UnknownVoice(String),
    #[error("the voice file {path} is not a voice: {reason}")]
    VoiceFile { path: std::path::PathBuf, reason: String },
    #[error("the speech model at {path} could not be opened: {reason}")]
    ModelFile { path: std::path::PathBuf, reason: String },
    #[error("no voice files were found in {0}")]
    NoVoices(std::path::PathBuf),
    #[error("the text could not be turned into sounds: {0}")]
    Phonemes(String),
    #[error("the speech model failed: {0}")]
    Model(String),
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
}

pub(crate) fn samples_to_ms(samples: usize, sample_rate: u32) -> u32 {
    if sample_rate == 0 {
        return 0;
    }
    let ms = (samples as u64).saturating_mul(1000) / u64::from(sample_rate);
    u32::try_from(ms).unwrap_or(u32::MAX)
}
