//! A sentence handed over in pieces, so that its beginning is heard while the rest is made.

use std::time::Duration;

use super::{SpeechEngine, SpeechError, Speed, Stop, Utterance};

/// A part of a spoken sentence. Its words' places are those in the whole text, and their times
/// are from where the piece begins.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub utterance: Utterance,
    /// A guess at how long the rest of the sentence takes to say. `None` when this is its end.
    pub rest_ms: Option<u32>,
}

/// A sentence that is being spoken. Dropping it leaves the rest unsaid.
pub trait Speaking {
    /// Makes the next piece, and gives `None` once all of the sentence has been said.
    ///
    /// `patience` is how long it may take. As much is made as can be in that time, at best all
    /// that is left: every cut is one more than the voice would like. It is not a promise: a
    /// piece too short to sound natural is not made, whatever the hurry. With
    /// [`Duration::MAX`] the sentence is cut only where the engine cannot do otherwise.
    ///
    /// Asked to `stop`, it leaves off as soon as it can, with [`SpeechError::Stopped`]. After an
    /// error nothing more is to be expected of the sentence.
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError>;
}

/// A sentence that is there already, as one piece.
pub(crate) struct Whole(pub Option<Utterance>);

impl Speaking for Whole {
    fn next(&mut self, _patience: Duration, _stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        Ok(self.0.take().map(|utterance| Piece { utterance, rest_ms: None }))
    }
}

/// Speaks a whole sentence as [`SpeechEngine::speak`] does, but leaves off with
/// [`SpeechError::Stopped`] when nobody wants it any more.
pub fn speak_unless_stopped(
    engine: &dyn SpeechEngine,
    text: &str,
    voice: &str,
    speed: Speed,
    stop: &Stop,
) -> Result<Utterance, SpeechError> {
    let mut speaking = engine.begin(text, voice, speed)?;
    let mut whole = Utterance::nothing(engine.sample_rate());
    while let Some(piece) = speaking.next(Duration::MAX, stop)? {
        whole.append(piece.utterance);
    }
    Ok(whole)
}
