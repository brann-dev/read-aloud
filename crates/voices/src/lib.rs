//! The voices that ask for a graphics card, Ming's and Qwen's, for the app.
//!
//! They are spoken by the helper, a program of its own (`readaloud-helper`): a fault in audio.cpp or in a
//! graphics driver ends that, and here it is an error. [`Speaker`] starts the helper, speaks through it,
//! stops it, and starts it again. No wait on it is without an end ([`Patience`]).
//!
//! What it is fed with is in [`feeding`]. Numbers have to be written out by the caller: Ming says 183
//! wrong, and "one hundred and eighty-three" right.
//!
//! Neither engine tells when a word is said, nor that it has left one out, which Ming now and then does.
//! What is known, to the sample, is where each piece begins and ends ([`Part`]), and one of them can be
//! spoken again by itself in another way ([`Speaker::speak_again`]).

pub mod cards;
mod cut;
mod engine;
pub mod feeding;
pub mod files;
pub mod levels;
mod run;
mod running;
mod speaker;
mod taking;

pub use engine::{Neighbours, OnCard, OneVoice, REST_AFTER, Set};
pub use readaloud_helper::protocol::{Card, CardKind, EngineKind, Failure, SAMPLE_RATE, Step};
pub use run::InOneGo;
pub use running::{Patience, Program};
pub use speaker::{Part, Reading, Speaker, Voice, VoiceFile, VoiceSource, VoicesError};
