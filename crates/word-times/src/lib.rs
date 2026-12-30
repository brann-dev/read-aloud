//! When each word of a spoken sentence is said, for speech engines that do not tell.
//!
//! What is said is known, and only when is not. So a small network looks at the sound, a hundredth
//! of a second at a time, and says how well each of the sounds of English fits there (`network`);
//! and of all the ways to lay the words' sounds along the sentence, one after another with pauses
//! between words where there are any, the one that fits best is taken (`path`).
//!
//! It knows nothing of any engine. It takes samples at any rate from 16,000 a second on, and the
//! words' sounds in the letters that the voices' dictionaries are written in (misaki's: A as in
//! "say", ʃ as in "she"). The weights are inside the crate, and `data/NOTICE.md` says how they were
//! made. How far off the times are: docs/results/word-times.md.

mod fourier;
mod network;
mod path;
mod spectrum;

use network::Network;

/// How long each step is that the sound is looked at in.
const STEP_MS: u32 = 10;
/// By so much the way through the sentence comes to a word too early, measured against Kokoro's own
/// times: the network begins to hear a sound before most of what it looks at is that sound.
const EARLY_MS: u32 = 10;

/// When a word is said, in milliseconds from the first sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said {
    pub start_ms: u32,
    pub end_ms: u32,
}

/// Finds words in speech.
#[derive(Debug)]
pub struct WordTimes {
    network: Network,
}

impl Default for WordTimes {
    fn default() -> Self {
        Self::new()
    }
}

/// So much of the end of a sentence that is still being made is not relied on: what a sound is, is
/// told by what comes after it too, and the word there may go on.
const UNSURE_MS: u32 = 300;

impl WordTimes {
    pub fn new() -> Self {
        Self { network: Network::built_in() }
    }

    /// The time of each word of a sentence, all of which is there. `words` has the sounds of each, in
    /// their order; one without a sound that is known is taken for something that is said, whatever
    /// that is. The times follow each other and lie inside the audio.
    pub fn of(&self, samples: &[f32], rate: u32, words: &[&str]) -> Vec<Said> {
        self.find(samples, rate, words, true)
    }

    /// The same for the beginning of a sentence whose end is still to come: the words that have been
    /// said by then, as far as that is certain.
    pub fn so_far(&self, samples: &[f32], rate: u32, words: &[&str]) -> Vec<Said> {
        let mut found = self.find(samples, rate, words, false);
        let sure = length_ms(samples, rate).saturating_sub(UNSURE_MS);
        found.truncate(found.iter().take_while(|word| word.end_ms <= sure).count());
        found
    }

    fn find(&self, samples: &[f32], rate: u32, words: &[&str], is_whole: bool) -> Vec<Said> {
        let length = length_ms(samples, rate);
        if words.is_empty() || length < STEP_MS {
            return vec![Said { start_ms: 0, end_ms: length }; if is_whole { words.len() } else { 0 }];
        }
        let fits = self.network.fits(&spectrum::of(samples, rate));
        let sounds: Vec<Vec<u8>> = words.iter().map(|word| self.network.sounds(word)).collect();
        let at = |step: usize| {
            let ms = u32::try_from(step).unwrap_or(u32::MAX).saturating_mul(STEP_MS);
            if step == 0 { 0 } else { ms.saturating_add(EARLY_MS).min(length) }
        };
        path::best(&fits, &sounds, is_whole)
            .into_iter()
            .map(|steps| Said { start_ms: at(steps.start), end_ms: at(steps.end) })
            .collect()
    }
}

fn length_ms(samples: &[f32], rate: u32) -> u32 {
    u32::try_from(samples.len() as u64 * 1000 / u64::from(rate.max(1))).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_said_in_nothing() {
        let times = WordTimes::new();
        assert!(times.of(&[], 24_000, &[]).is_empty());
        assert!(times.of(&[0.0; 4800], 24_000, &[]).is_empty());
        assert_eq!(times.of(&[], 24_000, &["wˈɪn"]), [Said { start_ms: 0, end_ms: 0 }]);
        assert!(times.so_far(&[0.0; 100], 24_000, &["wˈɪn"]).is_empty());
    }

    #[test]
    fn every_word_has_a_time_in_its_order_whatever_the_sound_is() {
        let times = WordTimes::new();
        let hiss: Vec<f32> =
            (0..24_000_u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 20) as f32 / 9000.0 - 0.2).collect();
        // Also more words than there is time for, and one in letters nobody knows.
        for count in [1, 5, 60] {
            let words = ["wˈɪnd", "", "東京"].repeat(count);
            for sound in [&hiss[..], &[0.0; 24_000]] {
                let found = times.of(sound, 24_000, &words);
                assert_eq!(found.len(), words.len());
                assert!(found.iter().all(|word| word.start_ms <= word.end_ms && word.end_ms <= 1000));
                assert!(found.windows(2).all(|two| two[0].end_ms <= two[1].start_ms), "{found:?}");
            }
        }
    }
}
