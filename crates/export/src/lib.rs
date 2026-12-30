//! Narration written to MP3 files, for listening on a phone or a music player.
//!
//! [`Export::prepare`] looks what is there and writes nothing; [`Export::run`] asks for the
//! sound of one chapter after another and writes it. A document of one chapter becomes one
//! file, `Title.mp3`, and one of several a folder `Title` with a numbered file for each: that
//! plays in order in every player, while many pass over chapter marks inside one file.
//!
//! An export takes hours, so it can be stopped and carried on. A chapter has another name until
//! it is whole, and a small record in the folder says what each file was made from
//! (`record.rs`). Chapters that are there already are kept. Those that no longer fit, because
//! the voice, the speed or the text is another, are made again. All that are in another voice or at
//! another speed are deleted when the first new one is ready, so no folder ever holds two voices;
//! the others go one by one, each when the new one is ready that takes its place.
//!
//! Where the sound comes from is not this crate's business, nor how long it takes.

mod export;
mod file;
#[cfg(feature = "lame")]
mod lame;
#[cfg(not(feature = "lame"))]
#[path = "no_lame.rs"]
mod lame;
mod names;
mod record;
mod tag;

use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use export::Export;

/// Samples per second of the sound that is taken and of the files.
pub const SAMPLE_RATE: u32 = 24_000;
/// How much room a second of sound takes in the files: 96 kbit.
pub const BYTES_PER_SECOND: u32 = 12_000;

/// What is to be exported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub title: String,
    pub author: Option<String>,
    /// At least one.
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: Option<String>,
    /// What is read aloud. It is not written anywhere: it tells a chapter that is there already
    /// from another of the same name.
    pub text: String,
    /// What else decides how this chapter is read than [`Reading`], in the caller's own words: such
    /// as how a name in it is said. A chapter that was made in another manner is made again. Of
    /// this too only a fingerprint is written down.
    pub manner: String,
}

/// Who reads, and how fast. Files that differ in any of it do not sound alike, and are not left
/// in one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    /// The speech engine with its version, as it names itself.
    pub engine: String,
    pub voice: String,
    /// As the app writes it, for example `1.5`.
    pub speed: String,
}

/// How far an export is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The chapter that is being written, counted from 0.
    pub chapter: usize,
    pub chapters: usize,
    /// How much sound of this chapter has been written.
    pub chapter_audio: Duration,
    /// How much of the whole document has, with the chapters that were there before.
    pub audio: Duration,
}

/// What the caller says after each report of progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    On,
    /// Stop now. The chapters that are whole stay, and the next export carries on after them.
    Stop,
}

/// An export that is whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// The file, or the folder with the chapters.
    pub path: PathBuf,
    /// How many chapters were written now. The others were there already.
    pub written: usize,
    /// How long the whole of it plays.
    pub audio: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("stopped before the export was finished")]
    Stopped,
    #[error("there is not enough free space for {path}")]
    NoSpace { path: PathBuf },
    #[error("{path} cannot be written: {source}")]
    CannotWrite { path: PathBuf, source: std::io::Error },
    /// Nothing of it was touched.
    #[error("{path} is there already, and is not from an export of this document")]
    NameTaken { path: PathBuf },
    #[error("the MP3 encoder failed: {0}")]
    Encoder(String),
    /// The caller's own error, from where the sound comes from.
    #[error("there was no sound to write: {0}")]
    Speech(Box<dyn Error + Send + Sync>),
    #[error("the document has no chapters")]
    NoChapters,
    #[error("this build of the app cannot write MP3")]
    NoMp3,
}

fn duration(samples: u64) -> Duration {
    Duration::from_millis(samples.saturating_mul(1000) / u64::from(SAMPLE_RATE))
}
