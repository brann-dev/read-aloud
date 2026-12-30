//! From a text to the numbers that Phonon reads.
//!
//! Its `tokenizer.json` has four thousand pieces of words, each with how common it is. A word is cut
//! into those that are the most common together. What has no piece is given byte by byte.
//!
//! The library that such files are made with (`tokenizers`) would bring thirty packages for this one
//! search. That both give the same was checked on 2,716 lines.

use std::collections::HashMap;

use serde::Deserialize;

/// A space, as the pieces are written: "▁the" is a word's beginning.
const SPACE: char = '\u{2581}';
/// How much less than the rarest piece it counts when a letter has none.
const UNKNOWN: f64 = 10.0;

#[derive(Debug)]
pub(crate) struct Tokens {
    pieces: HashMap<String, (u32, f64)>,
    /// The pieces for single bytes, `<0x00>` and so on.
    bytes: Vec<Option<u32>>,
    /// No piece has more bytes.
    longest: usize,
    unknown: f64,
}

#[derive(Deserialize)]
struct File {
    model: Model,
}

#[derive(Deserialize)]
struct Model {
    #[serde(rename = "type")]
    kind: String,
    vocab: Vec<(String, f64)>,
}

impl Tokens {
    pub(crate) fn from_json(json: &[u8]) -> Result<Self, String> {
        let File { model } = serde_json::from_slice(json).map_err(|error| error.to_string())?;
        if model.kind != "Unigram" {
            return Err(format!("its pieces are of the kind {}, and not Unigram", model.kind));
        }
        let rarest = model.vocab.iter().map(|(_, common)| *common).fold(0.0, f64::min);
        let longest = model.vocab.iter().map(|(piece, _)| piece.len()).max().unwrap_or(0);
        let pieces: HashMap<_, _> =
            (0..).zip(model.vocab).map(|(row, (piece, common))| (piece, (row, common))).collect();
        let bytes = (0..=255).map(|byte: u8| pieces.get(&format!("<0x{byte:02X}>")).map(|(row, _)| *row));
        Ok(Self { bytes: bytes.collect(), pieces, longest, unknown: rarest - UNKNOWN })
    }

    pub(crate) fn of(&self, text: &str) -> Vec<u32> {
        let mut out = Vec::with_capacity(text.len() / 2);
        if text.is_empty() {
            return out;
        }
        let written = format!("{SPACE}{}", text.replace(' ', &SPACE.to_string()));
        // Each word by itself, with the space before it.
        let mut starts = written.match_indices(SPACE).map(|(at, _)| at).peekable();
        while let Some(start) = starts.next() {
            self.cut(&written[start..starts.peek().copied().unwrap_or(written.len())], &mut out);
        }
        out
    }

    fn cut(&self, word: &str, out: &mut Vec<u32>) {
        // For each place in the word the best way to come there: how common its pieces are together,
        // where the last of them begins, and which it is.
        let mut best: Vec<Option<(f64, usize, Option<u32>)>> = vec![None; word.len() + 1];
        best[0] = Some((0.0, 0, None));
        for (start, letter) in word.char_indices() {
            let Some((so_far, ..)) = best[start] else { continue };
            let mut reach = |end: usize, common: f64, piece: Option<u32>| {
                if best[end].is_none_or(|(known, ..)| so_far + common > known) {
                    best[end] = Some((so_far + common, start, piece));
                }
            };
            let ends = word[start..].char_indices().map(|(at, letter)| start + at + letter.len_utf8());
            for end in ends.take_while(|end| end - start <= self.longest) {
                if let Some((row, common)) = self.pieces.get(&word[start..end]) {
                    reach(end, *common, Some(*row));
                }
            }
            let alone = start + letter.len_utf8();
            if !self.pieces.contains_key(&word[start..alone]) {
                reach(alone, self.unknown, None);
            }
        }

        let first = out.len();
        let mut end = word.len();
        while end > 0 {
            let Some((_, start, piece)) = best[end] else { break };
            match piece {
                Some(row) => out.push(row),
                None => out.extend(
                    word.as_bytes()[start..end]
                        .iter()
                        .rev()
                        .filter_map(|byte| self.bytes[usize::from(*byte)]),
                ),
            }
            end = start;
        }
        out[first..].reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens() -> Tokens {
        let vocab = r#"[["<unk>",0],["▁",-3],["▁the",-2],["▁th",-2.5],["e",-1.5],["r",-3],["re",-3.5],["▁there",-7],
            ["t",-4],["h",-4],["<0xC3>",0],["<0xA9>",0]]"#;
        Tokens::from_json(format!(r#"{{"model":{{"type":"Unigram","vocab":{vocab}}}}}"#).as_bytes()).unwrap()
    }

    #[test]
    fn a_word_is_cut_into_the_pieces_that_are_the_most_common_together() {
        assert_eq!(tokens().of("the"), [2]);
        assert_eq!(tokens().of("there"), [2, 6], "the and re, and neither th and ere nor there");
        assert_eq!(tokens().of("the the"), [2, 2]);
        assert_eq!(tokens().of("het"), [1, 9, 4, 8]);
        assert!(tokens().of("").is_empty());
    }

    #[test]
    fn a_letter_without_a_piece_is_given_by_its_bytes() {
        assert_eq!(tokens().of("thé"), [3, 10, 11]);
        assert_eq!(tokens().of("х"), [1], "and one whose bytes have none is left out");
    }

    #[test]
    fn what_is_no_such_file_is_refused() {
        assert!(Tokens::from_json(b"{}").is_err());
        assert!(Tokens::from_json(br#"{"model":{"type":"BPE","vocab":[]}}"#).unwrap_err().contains("BPE"));
    }

    /// `tokens.jsonl` has a line `{"text": ..., "ids": [...]}` for each text, as the `tokenizers` crate
    /// cuts it.
    #[test]
    #[ignore = "needs Phonon's tokenizer.json and what the real one makes of some lines"]
    fn it_cuts_as_the_real_one_does() {
        #[derive(Deserialize)]
        struct Line {
            text: String,
            ids: Vec<u32>,
        }
        let read = |name: &str| std::fs::read(std::env::var(name).expect(name)).expect(name);
        let tokens = Tokens::from_json(&read("PHONON_TOKENIZER")).unwrap();
        let lines = String::from_utf8(read("PHONON_TOKENS")).unwrap();
        for line in lines.lines().map(|line| serde_json::from_str::<Line>(line).unwrap()) {
            assert_eq!(tokens.of(&line.text), line.ids, "{:?}", line.text);
        }
    }
}
