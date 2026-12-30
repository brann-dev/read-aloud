//! What speaks in the helper, behind a trait: [`serve`](crate::serve) can be tried without a card.

#[cfg(feature = "engine")]
mod audiocpp;
#[cfg(feature = "engine")]
mod library;

use std::path::Path;

use crate::protocol::{Card, EngineKind, Failure};

/// What speaks here, for whoever looks into it. Which version of it is in the file VERSION beside the library.
pub const NAME: &str = "audio.cpp";

/// A voice, as it is told of by the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Voice {
    /// One of the voice file's own, by its name there.
    BuiltIn(String),
    Recorded {
        /// The recording that it is taken from, at [`SAMPLE_RATE`](crate::protocol::SAMPLE_RATE).
        recording: Vec<f32>,
        /// What is said in it, word for word.
        words: String,
    },
}

/// Is given every stretch of sound as soon as it is made, with its rate, and says whether to go on.
pub type Heard<'a> = dyn FnMut(&[f32], u32) -> bool + 'a;

/// How a reading ended, when nothing went wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Said,
    /// The one who hears it did not want any more.
    BrokenOff,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct EngineError {
    pub failure: Failure,
    pub reason: String,
}

impl EngineError {
    pub fn new(failure: Failure, reason: impl Into<String>) -> Self {
        Self { failure, reason: reason.into() }
    }
}

/// Something that can open a voice file and speak with it.
pub trait Engine {
    /// The cards that it can work on, in the order of their numbers.
    fn cards(&mut self) -> Result<Vec<Card>, EngineError>;

    /// Opens a voice file, on a card or on the processor. What was open before is closed first, so
    /// that the two are never on the card together.
    fn open(&mut self, engine: EngineKind, file: &Path, card: Option<u32>) -> Result<(), EngineError>;

    /// Speaks a text in one go, with the voice file that is open. Another `take` is said in another way; how
    /// far the same one is said alike is told at [`Ask::Speak`](crate::protocol::Ask::Speak).
    fn speak(
        &mut self,
        voice: &Voice,
        text: &str,
        take: u32,
        heard: &mut Heard,
    ) -> Result<Ended, EngineError>;
}

/// The engine that this helper was built with, from the library in `folder`.
///
/// `None` in a helper that was built without the feature `engine`.
#[cfg(feature = "engine")]
pub fn real(folder: &Path) -> Option<Result<Box<dyn Engine + Send>, EngineError>> {
    Some(audiocpp::AudioCpp::load(folder).map(|engine| Box::new(engine) as Box<dyn Engine + Send>))
}

#[cfg(not(feature = "engine"))]
pub fn real(_folder: &Path) -> Option<Result<Box<dyn Engine + Send>, EngineError>> {
    None
}

/// Ends the program at once, also while the engine is in the middle of its work on another thread.
pub fn leave(code: i32) -> ! {
    #[cfg(feature = "engine")]
    library::leave(code);
    std::process::exit(code)
}
