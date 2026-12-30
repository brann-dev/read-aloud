//! A sentence in words, for an engine that is handed text and not sounds: a year, a price or "St." is said
//! as the app says it everywhere, and the person's own words as they spelled them.

use std::ops::Range;
use std::sync::Mutex;

use super::kokoro::phonemes::Phonemizer;
use super::kokoro::{self, Fallbacks};
use super::{Accent, OwnWord, SpeechError};

/// A sentence for an engine that is handed text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Written {
    /// With its numbers and short forms in words, and the person's own words as they are spelled.
    pub text: String,
    /// The words as they stand in the sentence as it was given, each with its sounds: what is heard
    /// when the sentence is spoken, more or less. One that nobody knows how to say has none.
    pub words: Vec<(Range<usize>, String)>,
}

/// Which rules for how words are said a text is written out by. Another number whenever they are others: it
/// belongs into the id of every engine that goes by them.
pub fn reading() -> u32 {
    kokoro::READING
}

/// Writes sentences out.
pub struct InWords(Mutex<Phonemizer>);

impl InWords {
    pub fn new(fallbacks: Fallbacks) -> Result<Self, SpeechError> {
        Phonemizer::new(fallbacks.american, fallbacks.british).map(|phonemizer| Self(Mutex::new(phonemizer)))
    }

    /// `own` are the words that somebody has said how to say.
    pub fn write(&self, text: &str, accent: Accent, own: &[OwnWord]) -> Result<Written, SpeechError> {
        self.0.lock().map_err(|_| poisoned())?.write(text, accent, own)
    }
}

/// What somebody typed to say how a word is said, "nih-KOHL", for such an engine to say by itself.
pub fn spelled(said: &str) -> Written {
    Written { text: kokoro::spelled_plainly(said), words: Vec::new() }
}

fn poisoned() -> SpeechError {
    SpeechError::Phonemes(
        "an earlier sentence ended in a crash, and the dictionaries were left unusable".to_string(),
    )
}
