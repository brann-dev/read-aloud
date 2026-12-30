//! A sentence in the output: as one sound, or as several that follow each other.

use std::collections::VecDeque;
use std::time::Duration;

use readaloud_core::speech::Piece;

use crate::Spoken;

/// A sentence as far as it was given to the output.
#[derive(Debug)]
pub(crate) struct Sounding {
    /// Its position is not kept here.
    spoken: Spoken,
    /// Where each of its sounds ends that the output still has, from the start of the sentence.
    ends_ms: VecDeque<u32>,
    /// How much of it has ended: where the sound begins that is heard now.
    passed_ms: u32,
    /// How long all of it is that was given to the output, in samples of this rate.
    samples: usize,
    sample_rate: u32,
    /// Nothing more comes of it.
    is_whole: bool,
}

impl Sounding {
    pub fn new(sentence: usize) -> Self {
        Self {
            spoken: Spoken { sentence, position_ms: 0, duration_ms: 0, words: Vec::new() },
            ends_ms: VecDeque::new(),
            passed_ms: 0,
            samples: 0,
            sample_rate: 0,
            is_whole: false,
        }
    }

    pub fn sentence(&self) -> usize {
        self.spoken.sentence
    }

    /// A guess until it is whole.
    pub fn duration_ms(&self) -> u32 {
        self.spoken.duration_ms
    }

    /// How much of it was given to the output.
    pub fn given_ms(&self) -> u32 {
        let ms = self.samples as u64 * 1000 / u64::from(self.sample_rate.max(1));
        u32::try_from(ms).unwrap_or(u32::MAX)
    }

    /// How many sounds of it the output still has.
    pub fn sounds(&self) -> usize {
        self.ends_ms.len()
    }

    /// Whether another piece of this sentence belongs to it.
    pub fn goes_on_with(&self, sentence: usize) -> bool {
        !self.is_whole && self.sentence() == sentence
    }

    /// Whether nothing more comes of it.
    pub fn is_whole(&self) -> bool {
        self.is_whole
    }

    /// Whether all of it has been heard.
    pub fn is_over(&self) -> bool {
        self.is_whole && self.ends_ms.is_empty()
    }

    /// Takes the next piece and gives the sound of it for the output, with so much silence
    /// after the last one.
    pub fn add(&mut self, piece: Piece, pause_ms: u32) -> (Vec<f32>, u32) {
        let before_ms = self.given_ms();
        let mut samples = piece.utterance.samples;
        self.sample_rate = piece.utterance.sample_rate;
        self.is_whole = piece.rest_ms.is_none();
        if self.is_whole {
            samples.resize(samples.len() + self.samples_in(pause_ms), 0.0);
        }
        self.samples += samples.len();
        self.ends_ms.push_back(self.given_ms());
        let rest_ms = piece.rest_ms.map_or(0, |rest_ms| rest_ms.saturating_add(pause_ms));
        self.spoken.duration_ms = self.given_ms().saturating_add(rest_ms);
        self.spoken.words.extend(piece.utterance.words.into_iter().map(|word| word.later(before_ms)));
        (samples, self.sample_rate)
    }

    /// The rest of it will not come. Gives the silence after it for the output, if there is any.
    pub fn end(&mut self, pause_ms: u32) -> Option<(Vec<f32>, u32)> {
        self.is_whole = true;
        let silence = vec![0.0; self.samples_in(pause_ms)];
        self.samples += silence.len();
        self.spoken.duration_ms = self.given_ms();
        if silence.is_empty() {
            return None;
        }
        self.ends_ms.push_back(self.given_ms());
        Some((silence, self.sample_rate))
    }

    fn samples_in(&self, ms: u32) -> usize {
        usize::try_from(u64::from(ms) * u64::from(self.sample_rate) / 1000).unwrap_or(0)
    }

    /// So many sounds have ended in the output. Says how many of them were of this sentence.
    pub fn pass(&mut self, sounds: usize) -> usize {
        let own = sounds.min(self.ends_ms.len());
        if let Some(end_ms) = self.ends_ms.drain(..own).next_back() {
            self.passed_ms = end_ms;
        }
        own
    }

    /// How far into it the voice is, when the output is so far into its sound.
    pub fn position_ms(&self, in_sound: Duration) -> u32 {
        // Between two sounds the output may still tell of the one before.
        let end_ms = self.ends_ms.front().copied().unwrap_or(self.passed_ms);
        let in_sound = u32::try_from(in_sound.as_millis()).unwrap_or(u32::MAX);
        self.passed_ms.saturating_add(in_sound).min(end_ms)
    }

    /// What is told of it when the voice is there.
    pub fn at(&self, position_ms: u32) -> Spoken {
        Spoken { position_ms, ..self.spoken.clone() }
    }
}
