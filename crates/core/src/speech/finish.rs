//! What is left to do for an engine that knows one pace and tells nothing about what it did: from its sound
//! to what every [`SpeechEngine`](super::SpeechEngine) gives. The sentence is as fast as was asked for
//! (`stretch`), as quiet at its ends as any ([`crate::pauses`]) and as loud as the other voices, and its words
//! have their times.

use std::ops::Range;

use readaloud_word_times::Said;

use super::stretch::Stretch;
use super::{Piece, Speed, Utterance, WordTiming};
use crate::pauses;

/// One sentence on its way from the engine to whoever asked for it, whole or in pieces.
pub struct Finish {
    rate: u32,
    speed: Speed,
    /// How much louder the voice is to be made, in decibels.
    gain: f32,
    /// Where the words are in the sentence as it was given.
    words: Vec<Range<usize>>,
    given: Given,
    stretch: Option<Stretch>,
}

/// How much of a sentence has been handed over: samples of its sound as it was made, samples of what
/// was made of them for the speed, and words.
#[derive(Default)]
struct Given {
    made: usize,
    heard: usize,
    words: usize,
}

impl Finish {
    pub fn new(rate: u32, speed: Speed, gain: f32, words: Vec<Range<usize>>) -> Self {
        let stretch = Some(Stretch::new(speed.factor(), rate));
        Self { rate, speed, gain, words, given: Given::default(), stretch }
    }

    /// How much of the sentence's sound has been handed over, in samples as they were made.
    pub fn given(&self) -> usize {
        self.given.made
    }

    /// What can be handed over of a sentence that goes on: up to the last word that is certain to be
    /// over. The sound goes on there without a seam, and if the rest is late nobody hears half a word.
    ///
    /// `sound` is all that was made of the sentence so far, and `said` are the words of it that have been
    /// said, by [`WordTimes::so_far`](readaloud_word_times::WordTimes::so_far).
    pub fn so_far(&mut self, sound: &[f32], said: &[Said]) -> Option<Piece> {
        if said.len() <= self.given.words {
            return None;
        }
        let cut =
            (said.last()?.end_ms as usize * self.rate as usize / 1000).clamp(self.given.made, sound.len());
        if cut == self.given.made {
            return None;
        }
        let out = self.stretch.as_mut()?.add(&sound[self.given.made..cut]);
        // The first piece has the silence that a sentence begins with, and no other has.
        let utterance = self.piece(out, said, cut, false);
        let left = self.words.len() - self.given.words;
        let heard_ms = self.given.heard as u64 * 1000 / u64::from(self.rate);
        let rest_ms = heard_ms * left as u64 / self.given.words.max(1) as u64;
        Some(Piece { utterance, rest_ms: Some(u32::try_from(rest_ms).unwrap_or(u32::MAX)) })
    }

    /// The rest, or all of it, of a sentence that has been said to its end. `said` has the time of every
    /// word.
    pub fn end(&mut self, sound: &[f32], said: &[Said]) -> Piece {
        let mut out = Vec::new();
        if let Some(mut stretch) = self.stretch.take() {
            out = stretch.add(&sound[self.given.made.min(sound.len())..]);
            out.extend(stretch.finish());
        }
        Piece { utterance: self.piece(out, said, sound.len(), true), rest_ms: None }
    }

    /// Makes a piece of the sound that comes next, with those of the words that were not handed over yet.
    /// `said` are the times of all that have been said, at the engine's own pace.
    fn piece(&mut self, samples: Vec<f32>, said: &[Said], cut: usize, is_end: bool) -> Utterance {
        let is_first = self.given.made == 0;
        let before = self.given.heard as u64 * 1000 / u64::from(self.rate);
        let length = samples.len() as u64 * 1000 / u64::from(self.rate);
        let at = |ms: u32| {
            let heard = (f64::from(ms) / self.speed.factor()).round() as u64;
            u32::try_from(heard.saturating_sub(before).min(length)).unwrap_or(u32::MAX)
        };
        let new = self.words.iter().zip(said).skip(self.given.words);
        let words = new.map(|(text, said)| WordTiming {
            text: text.clone(),
            start_ms: at(said.start_ms),
            end_ms: at(said.end_ms),
        });
        let mut utterance = Utterance { words: words.collect(), samples, ..Utterance::nothing(self.rate) };
        self.given.words += utterance.words.len();
        self.given.heard += utterance.samples.len();
        self.given.made = cut;
        let silence =
            |is_at_that_end: bool, ms: u32| if is_at_that_end { self.speed.shorten(ms) } else { u32::MAX };
        utterance.trim_silence(silence(is_first, pauses::BEFORE_MS), silence(is_end, pauses::AFTER_MS));
        if is_end {
            utterance.fill_quiet_after(self.speed.shorten(pauses::AFTER_MS));
        }
        utterance.louder(self.gain);
        utterance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 24_000;

    /// A word of 200 ms for each number, with so many milliseconds of quiet before it, and 500 ms of quiet
    /// at the end.
    fn sentence(quiet_ms: &[usize]) -> (Vec<f32>, Vec<Said>) {
        let (mut sound, mut said) = (Vec::new(), Vec::new());
        for quiet in quiet_ms {
            sound.resize(sound.len() + quiet * 24, 0.0);
            let start_ms = (sound.len() / 24) as u32;
            sound.extend((0..4800).map(|n| 0.5 * (n as f32 * 0.05).sin()));
            said.push(Said { start_ms, end_ms: start_ms + 200 });
        }
        sound.resize(sound.len() + 500 * 24, 0.0);
        (sound, said)
    }

    fn finish(speed: f64) -> Finish {
        Finish::new(RATE, Speed::try_from(speed).unwrap(), 0.0, vec![0..3, 4..7, 8..11])
    }

    fn times(utterance: &Utterance) -> Vec<(u32, u32)> {
        utterance.words.iter().map(|word| (word.start_ms, word.end_ms)).collect()
    }

    #[test]
    fn a_whole_sentence_has_the_quiet_of_every_engine_around_it_and_its_words_move_with_it() {
        let (sound, said) = sentence(&[400, 50, 100]);
        let Piece { utterance, rest_ms } = finish(1.0).end(&sound, &said);
        assert_eq!(rest_ms, None);
        assert_eq!(times(&utterance), [(100, 300), (350, 550), (650, 850)]);
        assert!(utterance.duration_ms().abs_diff(1150) <= 1, "{}", utterance.duration_ms());
        // Twice as fast is half of everything, the quiet too.
        let Piece { utterance, .. } = finish(2.0).end(&sound, &said);
        assert!(utterance.duration_ms().abs_diff(575) <= 15, "{}", utterance.duration_ms());
    }

    #[test]
    fn in_pieces_it_comes_to_the_same_and_each_word_is_told_once() {
        let (sound, said) = sentence(&[400, 50, 100]);
        for speed in [1.0, 1.5] {
            let whole = finish(speed).end(&sound, &said).utterance;
            let mut finish = finish(speed);
            assert!(finish.so_far(&sound[..12_000], &[]).is_none(), "no word is over yet");
            let first = finish.so_far(&sound[..18_000], &said[..1]).expect("a word is over");
            assert!(first.rest_ms.is_some_and(|rest| rest > 0));
            assert!(finish.so_far(&sound[..19_000], &said[..1]).is_none(), "and nothing more is");
            assert!(finish.given() > 0);
            let mut pieces = first.utterance;
            let last = finish.end(&sound, &said);
            pieces.append(last.utterance);
            assert_eq!(pieces.samples.len(), whole.samples.len(), "at {speed}");
            for (one, other) in times(&pieces).into_iter().zip(times(&whole)) {
                assert!(one.0.abs_diff(other.0) <= 30 && one.1.abs_diff(other.1) <= 30, "at {speed}");
            }
            assert_eq!(pieces.words.len(), 3);
        }
    }
}
