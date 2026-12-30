//! The part of Read Aloud that has no window: text in, narrated audio out.
//!
//! - [`text`] splits a text into paragraphs and sentences, keeping where each came from.
//! - [`speech`] turns a sentence into audio with the time of every word. The model sits
//!   behind [`speech::SpeechEngine`], so another one can take its place.
//! - [`levels`] is the list of what can speak: the standard voices, and better ones that ask more of
//!   the computer.
//! - [`models`] fetches the files a voice needs: resumable, checked against a SHA-256.
//! - [`runtime`] loads ONNX Runtime from the library file shipped with the app.
//! - [`pauses`] says how long it is quiet between two sentences.
//! - [`narrate`] prepares sentences ahead of the listener.
//! - [`kept`] keeps sentences that were spoken, to be heard again.
//! - [`turns`] has what somebody listens to spoken before what can wait, and [`pace`] tells how
//!   long the rest will take.
//! - [`loudness`] measures how loud speech sounds.
//! - [`wav`] reads and writes sound files.
//!
//! Nothing here knows about Tauri, a window or a sound card, so all of it runs in tests
//! and from the command line (`crates/cli`).

pub mod kept;
pub mod levels;
pub mod loudness;
pub mod models;
pub mod narrate;
pub mod pace;
pub mod pauses;
pub mod runtime;
pub mod speech;
pub mod text;
pub mod turns;
pub mod wav;
