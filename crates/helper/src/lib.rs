//! What the helper is made of: the program that speaks with the voices that ask for a graphics card.
//!
//! It is a program of its own, started by the app (`readaloud-voices`), because a fault in audio.cpp or
//! in a graphics driver ends the program that it happens in. It talks over its standard input and output
//! and over nothing else ([`protocol`]), opens no file but the voice files in the folder that it is given,
//! and ends when its input does.
//!
//! - [`protocol`] is what is said between the two.
//! - [`serve`] answers it, with whatever [`engine::Engine`] it is given.
//! - [`resample`] brings the sound to the rate that the app plays.
//! - [`engine`] is what speaks. The real one is behind the feature `engine`.

pub mod engine;
pub mod protocol;
pub mod resample;
pub mod serve;
