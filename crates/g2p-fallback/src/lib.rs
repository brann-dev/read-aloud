//! Pronunciations for English words that are in no dictionary.
//!
//! This is the fallback network of [misaki](https://github.com/hexgrad/misaki)
//! (`FallbackNetwork` in `misaki/en.py`) in plain Rust: a BART model with one encoder and
//! one decoder layer that reads a word letter by letter and writes phonemes. The weights
//! are inside the crate; `data/NOTICE.md` says where they come from.
//!
//! It answers exactly as misaki does, which includes what may surprise a caller:
//!
//! - Upper and lower case are different letters to the network, and nothing is changed
//!   before it reads a word.
//! - A character it does not know, such as `é`, a digit, a space or a curly apostrophe, is
//!   read as "unknown". A word made of nothing else still gets an answer, a meaningless one.
//! - An answer ends after 18 phonemes, stress marks included, so the end of a very long
//!   word is missing.
//! - American answers can hold `ɾ` and `ʔ`. misaki turns them into `T` and `t` later, over
//!   its whole result, and so does the `misaki-rs` crate.

mod config;
mod network;
mod weights;

use config::{Config, END, FIRST_CHARACTER, START, UNKNOWN};
use network::Network;
use std::collections::HashMap;
use std::fmt;
use weights::Weights;

/// Which English the network speaks. Each has weights of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Accent {
    American,
    British,
}

/// The network could not be built from the files in the crate.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("the model's config.json cannot be read")]
    Config(#[source] serde_json::Error),
    #[error("the model's config.json has an unsupported {field}: {found}")]
    Unsupported { field: &'static str, found: String },
    #[error("the weight file is cut short or its header does not fit its data")]
    Truncated,
    #[error("the weight file's header cannot be read")]
    Header(#[source] serde_json::Error),
    #[error("the weight file has no tensor named {0}")]
    MissingTensor(String),
    #[error("tensor {name} is {found}, not {expected}")]
    WrongTensor { name: String, expected: String, found: String },
}

/// The network cannot read this input.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhonemizeError {
    #[error("there is no word to pronounce")]
    Empty,
    #[error("the word has {length} characters, and the network reads at most {limit}")]
    TooLong { length: usize, limit: usize },
}

/// The network for one accent, ready to use. It never changes after loading, so threads
/// can share one.
pub struct NeuralG2p {
    network: Network,
    graphemes: HashMap<char, usize>,
    phonemes: Vec<char>,
    longest_word: usize,
}

impl NeuralG2p {
    /// Loads the network for one accent from the weights embedded in the crate.
    pub fn new(accent: Accent) -> Result<Self, LoadError> {
        let (config, weights): (&str, &[u8]) = match accent {
            Accent::American => {
                (include_str!("../data/us/config.json"), include_bytes!("../data/us/model.safetensors"))
            }
            Accent::British => {
                (include_str!("../data/gb/config.json"), include_bytes!("../data/gb/model.safetensors"))
            }
        };
        let config = Config::parse(config)?;
        Ok(Self {
            network: Network::load(&config, &Weights::parse(weights)?)?,
            // "_" stands in the four special places too; the last one wins, as in misaki,
            // which makes it unknown.
            graphemes: (config.grapheme_chars.chars().enumerate())
                .map(|(token, character)| (character, token))
                .collect(),
            phonemes: config.phoneme_chars.chars().collect(),
            longest_word: config.max_position_embeddings - 2,
        })
    }

    /// Phonemes for one word, in misaki's phoneme alphabet (what Kokoro reads).
    ///
    /// The answer can be empty: the British network has nothing to say to a lone `'`.
    pub fn phonemize(&self, word: &str) -> Result<String, PhonemizeError> {
        let length = word.chars().count();
        if length == 0 {
            return Err(PhonemizeError::Empty);
        }
        if length > self.longest_word {
            return Err(PhonemizeError::TooLong { length, limit: self.longest_word });
        }

        let mut tokens = Vec::with_capacity(length + 2);
        tokens.push(START);
        tokens
            .extend(word.chars().map(|character| self.graphemes.get(&character).copied().unwrap_or(UNKNOWN)));
        tokens.push(END);

        // The network has a few more output numbers than there are phonemes. misaki leaves
        // such a number out of the answer, and so does this.
        Ok((self.network.generate(&tokens).into_iter())
            .filter(|&token| token >= FIRST_CHARACTER)
            .filter_map(|token| self.phonemes.get(token))
            .collect())
    }
}

impl fmt::Debug for NeuralG2p {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("NeuralG2p").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_word_is_an_error() {
        for accent in [Accent::American, Accent::British] {
            let g2p = NeuralG2p::new(accent).unwrap();
            assert_eq!(g2p.phonemize(""), Err(PhonemizeError::Empty));
        }
    }

    #[test]
    fn a_word_longer_than_the_networks_positions_is_an_error() {
        let g2p = NeuralG2p::new(Accent::American).unwrap();
        assert!(g2p.phonemize(&"a".repeat(62)).is_ok());
        assert_eq!(g2p.phonemize(&"a".repeat(63)), Err(PhonemizeError::TooLong { length: 63, limit: 62 }));
        // Characters count, not bytes.
        assert!(g2p.phonemize(&"é".repeat(62)).is_ok());
        assert!(g2p.phonemize(&"a".repeat(1_000_000)).is_err());
    }

    #[test]
    fn characters_the_network_does_not_know_are_all_read_alike() {
        let g2p = NeuralG2p::new(Accent::American).unwrap();
        let unknown = g2p.phonemize("caf\u{e9}").unwrap();
        for word in ["caf_", "caf7", "caf ", "caf\0", "caf\u{1f642}"] {
            assert_eq!(g2p.phonemize(word).unwrap(), unknown, "{word:?}");
        }
    }

    #[test]
    fn an_answer_has_at_most_18_phonemes() {
        let g2p = NeuralG2p::new(Accent::American).unwrap();
        let phonemes = g2p.phonemize("antidisestablishmentarianism").unwrap();
        assert_eq!(phonemes.chars().count(), 18);
    }

    #[test]
    fn threads_can_share_one_network() {
        fn shareable<T: Send + Sync>() {}
        shareable::<NeuralG2p>();
    }
}
