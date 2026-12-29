//! From a sentence to the numbers Kokoro reads.
//!
//! The sounds come from `misaki-rs`, a Rust port of the phonemizer Kokoro was trained
//! with. Every sound is one character, and every character has a number in Kokoro's
//! table (`vocab.json`). What is kept beside the numbers is which of them belong to which
//! word of the text, so that the words can be timed afterwards.

use std::collections::HashMap;
use std::ops::Range;

use misaki_rs::{Fallback, G2P, Language, MToken};

use crate::speech::{Accent, SpeechError};

/// Kokoro takes at most 510 sounds at a time, and is at its best well below that.
pub(crate) const MAX_TOKENS: usize = 510;
const COMFORTABLE_TOKENS: usize = 380;

/// A sentence as Kokoro reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Phonemized {
    /// The sounds, as rows of Kokoro's table, without the padding at the ends.
    pub tokens: Vec<i64>,
    pub words: Vec<Word>,
    /// Where a new word, or a punctuation mark, begins: places the sentence may be cut.
    pub breaks: Vec<Break>,
    /// Words that have no pronunciation, as they stand in the text.
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Word {
    /// The word's place in the text, in bytes.
    pub text: Range<usize>,
    /// Its sounds, as a range of [`Phonemized::tokens`].
    pub tokens: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Break {
    /// A cut here puts `tokens[..at]` in one piece and the rest in the next.
    pub at: usize,
    /// True when what came just before is a pause in speech: a comma, a full stop.
    pub after_pause: bool,
}

pub(crate) struct Phonemizer {
    american: G2P,
    british: G2P,
    table: HashMap<char, i64>,
    space: i64,
}

impl Phonemizer {
    /// `fallback` makes a pronunciation for a word the dictionaries do not have.
    pub(crate) fn new(
        american: Option<Box<dyn Fallback>>,
        british: Option<Box<dyn Fallback>>,
    ) -> Result<Self, SpeechError> {
        let table: HashMap<String, i64> =
            serde_json::from_str(include_str!("vocab.json")).map_err(|error| {
                SpeechError::Phonemes(format!("Kokoro's table of sounds is damaged: {error}"))
            })?;
        let table: HashMap<char, i64> = table
            .into_iter()
            .filter_map(|(sound, row)| {
                let mut letters = sound.chars();
                match (letters.next(), letters.next()) {
                    (Some(letter), None) => Some((letter, row)),
                    _ => None,
                }
            })
            .collect();
        let space = *table
            .get(&' ')
            .ok_or_else(|| SpeechError::Phonemes("Kokoro's table of sounds has no space".to_string()))?;
        Ok(Self {
            american: G2P::with_fallback(Language::EnglishUS, american),
            british: G2P::with_fallback(Language::EnglishGB, british),
            table,
            space,
        })
    }

    pub(crate) fn phonemize(&self, text: &str, accent: Accent) -> Result<Phonemized, SpeechError> {
        let g2p = match accent {
            Accent::American => &self.american,
            Accent::British => &self.british,
        };
        let (_, tokens) = g2p.g2p(text).map_err(|error| SpeechError::Phonemes(error.to_string()))?;
        Ok(self.assemble(text, &tokens))
    }

    fn assemble(&self, text: &str, tokens: &[MToken]) -> Phonemized {
        let mut out = Phonemized::default();
        let mut cursor = 0;
        let mut after_pause = false;
        for token in tokens {
            let place = text[cursor..].find(token.text.as_str()).map(|found| {
                let start = cursor + found;
                start..start + token.text.len()
            });
            if let Some(place) = &place {
                cursor = place.end;
            }
            let is_word = token.text.chars().any(char::is_alphanumeric);
            let start = out.tokens.len();
            if start > 0 {
                out.breaks.push(Break { at: start, after_pause });
            }
            match &token.phonemes {
                Some(sounds) => {
                    out.tokens.extend(sounds.chars().filter_map(|sound| self.table.get(&sound).copied()))
                }
                None if is_word => out.skipped.push(token.text.clone()),
                None => {}
            }
            let end = out.tokens.len();
            if is_word
                && end > start
                && let Some(place) = place
            {
                out.words.push(Word { text: place, tokens: start..end });
            }
            after_pause = !is_word && end > start;
            if !token.whitespace.is_empty() && end > 0 && out.tokens.last() != Some(&self.space) {
                out.tokens.push(self.space);
            }
        }
        while out.tokens.last() == Some(&self.space) {
            out.tokens.pop();
        }
        let length = out.tokens.len();
        out.breaks.retain(|cut| cut.at < length);
        out
    }
}

/// Cuts a sentence that is too long for the model into pieces it can take, at a pause
/// where there is one, between words where there is not.
pub(crate) fn pieces(sentence: &Phonemized) -> Vec<Range<usize>> {
    let total = sentence.tokens.len();
    let mut found = Vec::new();
    let mut start = 0;
    while total - start > COMFORTABLE_TOKENS {
        let window = start + 1..=start + COMFORTABLE_TOKENS;
        let candidates = || sentence.breaks.iter().filter(|cut| window.contains(&cut.at));
        let cut = candidates()
            .rfind(|cut| cut.after_pause)
            .or_else(|| candidates().next_back())
            .map_or(start + COMFORTABLE_TOKENS.min(MAX_TOKENS), |cut| cut.at);
        found.push(start..cut);
        start = cut;
    }
    if start < total {
        found.push(start..total);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phonemizer() -> Phonemizer {
        Phonemizer::new(None, None).expect("the table of sounds is part of the program")
    }

    #[test]
    fn words_keep_their_place_in_the_text() {
        let text = "The quick brown fox, they said, jumps.";
        let spoken = phonemizer().phonemize(text, Accent::American).expect("plain English");
        let words: Vec<&str> = spoken.words.iter().map(|word| &text[word.text.clone()]).collect();
        assert_eq!(words, ["The", "quick", "brown", "fox", "they", "said", "jumps"]);
        assert!(spoken.skipped.is_empty());
        for pair in spoken.words.windows(2) {
            assert!(pair[0].tokens.end <= pair[1].tokens.start, "words must not share sounds");
        }
        assert!(spoken.words.iter().all(|word| word.tokens.end <= spoken.tokens.len()));
    }

    #[test]
    fn the_two_accents_differ() {
        let phonemizer = phonemizer();
        let american = phonemizer.phonemize("The water was rather hot.", Accent::American).expect("English");
        let british = phonemizer.phonemize("The water was rather hot.", Accent::British).expect("English");
        assert_ne!(american.tokens, british.tokens);
    }

    #[test]
    fn a_word_no_dictionary_has_is_named_not_spoken() {
        let spoken = phonemizer().phonemize("He said qzxwv twice.", Accent::American).expect("English");
        assert_eq!(spoken.skipped, ["qzxwv"]);
        assert_eq!(spoken.words.len(), 3);
    }

    #[test]
    fn nothing_to_say() {
        let phonemizer = phonemizer();
        for text in ["", "   ", "\n"] {
            let spoken = phonemizer.phonemize(text, Accent::American).expect("empty is fine");
            assert!(spoken.tokens.is_empty(), "{text:?} gave {:?}", spoken.tokens);
            assert!(spoken.words.is_empty());
        }
    }

    #[test]
    fn numbers_and_money_are_spoken() {
        let text = "It cost $12,500 in 1987.";
        let spoken = phonemizer().phonemize(text, Accent::American).expect("English");
        assert!(spoken.skipped.is_empty(), "skipped {:?}", spoken.skipped);
        assert!(
            spoken.tokens.len() > 40,
            "only {} sounds for a sentence with two numbers",
            spoken.tokens.len()
        );
    }

    fn long(words: usize, comma_every: usize) -> Phonemized {
        let mut sentence = Phonemized::default();
        for word in 0..words {
            if word > 0 {
                let after_pause = word % comma_every == 0;
                if after_pause {
                    sentence.tokens.push(3);
                }
                sentence.tokens.push(16);
                sentence.breaks.push(Break { at: sentence.tokens.len(), after_pause });
            }
            sentence.tokens.extend([50, 51, 52, 53, 54]);
        }
        sentence
    }

    #[test]
    fn a_short_sentence_is_one_piece() {
        let sentence = long(20, 7);
        assert_eq!(pieces(&sentence), [0..sentence.tokens.len()]);
        assert!(pieces(&Phonemized::default()).is_empty());
    }

    #[test]
    fn a_long_sentence_is_cut_at_pauses_and_nothing_is_lost() {
        let sentence = long(400, 9);
        let cut = pieces(&sentence);
        assert!(cut.len() > 1);
        assert_eq!(cut.first().map(|piece| piece.start), Some(0));
        assert_eq!(cut.last().map(|piece| piece.end), Some(sentence.tokens.len()));
        for pair in cut.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
        for piece in &cut {
            assert!(piece.len() <= COMFORTABLE_TOKENS);
        }
        for piece in &cut[..cut.len() - 1] {
            assert_eq!(sentence.tokens[piece.end - 2], 3, "a piece should end after a comma");
        }
    }

    #[test]
    fn a_long_sentence_with_no_pause_is_cut_between_words() {
        let sentence = long(400, usize::MAX);
        let cut = pieces(&sentence);
        assert!(cut.len() > 1);
        for piece in &cut[..cut.len() - 1] {
            assert_eq!(sentence.tokens[piece.end - 1], 16, "a piece should end after a space");
        }
    }

    #[test]
    fn one_endless_word_is_still_cut() {
        let sentence = Phonemized { tokens: vec![50; 2000], ..Phonemized::default() };
        let cut = pieces(&sentence);
        assert!(cut.iter().all(|piece| piece.len() <= MAX_TOKENS));
        assert_eq!(cut.iter().map(Range::len).sum::<usize>(), 2000);
    }
}
