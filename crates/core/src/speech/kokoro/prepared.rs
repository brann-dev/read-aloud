//! A text as the phonemizer is given it, and the way back from there.
//!
//! The phonemizer takes a line break, two spaces or a tab for a word and hangs it on the next one,
//! and its dictionaries have no word with a letter outside a to z in it: "café" was left out. So
//! white space becomes one plain space, and a word it cannot know is written with plain letters.
//! What is marked on the screen are the words as they stand in the text, so every place in the one
//! can be found in the other.

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

#[derive(Debug, Default)]
pub(super) struct Prepared {
    pub text: String,
    /// In their order, and without a gap: a part of the text that is given on, and the part of the
    /// text as it stands that it was made from.
    parts: Vec<(Range<usize>, Range<usize>)>,
}

impl Prepared {
    /// `is_known` says whether the dictionaries have a word as it is written. `apart` are the places
    /// of marks, one byte each, that are to be spaces, so that the words beside them stand alone.
    pub(super) fn new(original: &str, apart: &[usize], is_known: impl Fn(&str) -> bool) -> Self {
        let mut prepared = Self::default();
        let mut rest = 0;
        while let Some(sign) = original[rest..].chars().next() {
            let run = |belongs: fn(char) -> bool| {
                let after = original[rest..].find(|sign| !belongs(sign));
                rest..after.map_or(original.len(), |length| rest + length)
            };
            let (part, instead) = if apart.contains(&rest) {
                (rest..rest + 1, Some(" ".to_string()))
            } else if sign.is_whitespace() {
                (run(char::is_whitespace), Some(" ".to_string()))
            } else if is_unseen(sign) {
                (run(is_unseen), Some(String::new()))
            } else if is_of_a_word(sign) {
                let part = run(|sign| is_of_a_word(sign) || is_unseen(sign));
                let word = &original[part.clone()];
                (part, if word.is_ascii() { None } else { spelled_out(word, &is_known) })
            } else {
                (rest..rest + sign.len_utf8(), None)
            };
            rest = part.end;
            prepared.push(original, part, instead.as_deref());
        }
        prepared
    }

    fn push(&mut self, original: &str, part: Range<usize>, instead: Option<&str>) {
        let start = self.text.len();
        self.text.push_str(instead.unwrap_or(&original[part.clone()]));
        self.parts.push((start..self.text.len(), part));
    }

    /// Where in the original a word is that is here in the text that was given on.
    pub(super) fn original(&self, place: &Range<usize>) -> Range<usize> {
        self.start(place.start)..self.end(place.end)
    }

    fn start(&self, at: usize) -> usize {
        let after = self.parts.partition_point(|(here, _)| here.end <= at);
        self.parts.get(after).map_or(0, |(here, there)| {
            if here.len() == there.len() { there.start + (at - here.start) } else { there.start }
        })
    }

    fn end(&self, at: usize) -> usize {
        let holding = self.parts.partition_point(|(here, _)| here.end < at);
        self.parts.get(holding).map_or(0, |(here, there)| {
            if here.len() == there.len() { there.start + (at - here.start) } else { there.end }
        })
    }
}

fn is_of_a_word(sign: char) -> bool {
    sign.is_alphabetic() || is_combining_mark(sign)
}

/// What is there for a screen and says nothing: a place where a word may be broken, a space of no
/// width.
fn is_unseen(sign: char) -> bool {
    matches!(sign, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}')
}

/// What to give on for a word that has more than the letters a to z in it. `None` where it is best
/// as it stands.
fn spelled_out(word: &str, is_known: impl Fn(&str) -> bool) -> Option<String> {
    let whole: String = word.nfc().filter(|letter| !is_unseen(*letter)).collect();
    if is_known(&whole) { Some(whole).filter(|whole| whole != word) } else { plain(word) }
}

/// A word with nothing but the letters a to z in it: "cafe", "Zoe", "Strasse". `None` for one that
/// is in other letters altogether.
fn plain(word: &str) -> Option<String> {
    let mut out = String::with_capacity(word.len());
    for letter in word.nfd().filter(|letter| !is_combining_mark(*letter) && !is_unseen(*letter)) {
        match letter {
            'a'..='z' | 'A'..='Z' => out.push(letter),
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'Æ' => out.push_str("Ae"),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("Oe"),
            'ø' => out.push('o'),
            'Ø' => out.push('O'),
            'ł' => out.push('l'),
            'Ł' => out.push('L'),
            'đ' | 'ð' => out.push('d'),
            'Đ' | 'Ð' => out.push('D'),
            'þ' => out.push_str("th"),
            'Þ' => out.push_str("Th"),
            'ı' => out.push('i'),
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepare(text: &str) -> Prepared {
        Prepared::new(text, &[], |word| word == "piñata")
    }

    /// The words that are given on, each with the one it stands for.
    fn pairs(text: &str) -> Vec<(String, &str)> {
        let prepared = prepare(text);
        let mut at = 0;
        let words = prepared.text.split(' ').map(|word| {
            let place = at..at + word.len();
            at = place.end + 1;
            (word.to_string(), &text[prepared.original(&place)])
        });
        words.filter(|(word, _)| !word.is_empty()).collect()
    }

    #[test]
    fn a_plain_text_stays_as_it_is() {
        let text = "It cost $12,500 (in 1987), she said: \u{201c}Too much!\u{201d}";
        assert_eq!(prepare(text).text, text);
        assert!(pairs(text).iter().all(|(here, there)| here == there));
        assert_eq!(prepare("").text, "");
    }

    #[test]
    fn white_space_of_any_kind_is_one_space_and_no_word_moves() {
        let text = "One\ntwo  three\t\u{a0}four \r\n five.";
        assert_eq!(prepare(text).text, "One two three four five.");
        let words: Vec<&str> = pairs(text).into_iter().map(|(_, there)| there).collect();
        assert_eq!(words, ["One", "two", "three", "four", "five."]);
    }

    #[test]
    fn a_word_with_accents_is_written_plainly_unless_it_is_known() {
        let text = "Zoë\u{2019}s café, naïve piñata: Stra\u{df}e, Nguy\u{1ec5}n, Łódź.";
        assert_eq!(prepare(text).text, "Zoe\u{2019}s cafe, naive piñata: Strasse, Nguyen, Lodz.");
        let there: Vec<&str> = pairs(text).into_iter().map(|(_, there)| there).collect();
        assert_eq!(
            there,
            ["Zoë\u{2019}s", "café,", "naïve", "piñata:", "Stra\u{df}e,", "Nguy\u{1ec5}n,", "Łódź."]
        );
        // The accent as a sign of its own, after its letter.
        assert_eq!(pairs("cafe\u{301} now"), [("cafe".into(), "cafe\u{301}"), ("now".into(), "now")]);
        assert_eq!(pairs("pin\u{303}ata"), [("piñata".into(), "pin\u{303}ata")]);
    }

    #[test]
    fn a_word_in_other_letters_is_left_to_itself() {
        for text in ["東京 in May", "Москва", "α and β"] {
            assert_eq!(prepare(text).text, text);
        }
    }

    #[test]
    fn what_nobody_sees_does_not_break_a_word() {
        let text = "inter\u{ad}national law\u{200b}.";
        assert_eq!(prepare(text).text, "international law.");
        assert_eq!(pairs(text)[0], ("international".into(), "inter\u{ad}national"));
    }

    #[test]
    fn a_mark_can_be_made_a_space() {
        let text = "Nguyen-Smith-Jones";
        let prepared = Prepared::new(text, &[6], |_| false);
        assert_eq!(prepared.text, "Nguyen Smith-Jones");
        assert_eq!(prepared.original(&(7..18)), 7..18);
    }
}
