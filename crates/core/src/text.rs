//! Splitting a text into the pieces that are spoken one at a time.
//!
//! A [`Passage`] keeps the text exactly as it came in. Every [`Sentence`] is a byte range
//! of that text, so the screen can mark what is being spoken without a second copy.

use std::ops::Range;

use crate::pauses::Standing;

/// A text, with where its paragraphs and sentences are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    text: String,
    sentences: Vec<Sentence>,
}

/// One sentence of a [`Passage`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    /// Which paragraph it belongs to, counted from 0.
    pub paragraph: usize,
    /// Where it is in the passage's text, in bytes. Never empty, never starts or ends in
    /// white space.
    pub range: Range<usize>,
}

impl Passage {
    /// Splits plain text. A blank line ends a paragraph. `language` is a code such as
    /// `"en"`; a language the splitter does not know is split by its general rules.
    pub fn from_plain_text(text: impl Into<String>, language: &str) -> Self {
        let text = text.into();
        let mut sentences = Vec::new();
        for (paragraph, range) in paragraphs(&text).into_iter().enumerate() {
            let start = range.start;
            let mut offset = 0;
            for piece in sentencex::segment(language, &text[range]) {
                let begin = start + offset;
                offset += piece.len();
                if let Some(trimmed) = trim(&text, begin..begin + piece.len()) {
                    sentences.push(Sentence { paragraph, range: trimmed });
                }
            }
        }
        Self { text, sentences }
    }

    /// The text as it came in.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The sentences, in reading order.
    pub fn sentences(&self) -> &[Sentence] {
        &self.sentences
    }

    /// The words of one sentence.
    pub fn sentence_text(&self, sentence: &Sentence) -> &str {
        &self.text[sentence.range.clone()]
    }

    /// Where each sentence stands, which is what the silence between two goes by. `headings` says which
    /// paragraphs are headings, in their order, and `chapter` is the number of the chapter that this
    /// text is.
    pub fn standings(&self, chapter: usize, headings: &[usize]) -> impl Iterator<Item = Standing> {
        self.sentences.iter().map(move |sentence| Standing {
            chapter,
            paragraph: sentence.paragraph,
            is_heading: headings.binary_search(&sentence.paragraph).is_ok(),
            has_words: self.sentence_text(sentence).contains(char::is_alphanumeric),
        })
    }

    /// True when there is nothing to read.
    pub fn is_empty(&self) -> bool {
        self.sentences.is_empty()
    }
}

/// The byte ranges of the paragraphs: runs of lines with no blank line between them.
fn paragraphs(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut current: Option<Range<usize>> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let range = offset..offset + line.len();
        offset = range.end;
        if line.trim().is_empty() {
            found.extend(current.take());
        } else {
            current = Some(match current {
                Some(open) => open.start..range.end,
                None => range,
            });
        }
    }
    found.extend(current);
    found
}

/// The range without the white space at its ends, or `None` when nothing is left.
fn trim(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let piece = &text[range.clone()];
    let trimmed = piece.trim();
    if trimmed.is_empty() {
        return None;
    }
    let start = range.start + (piece.len() - piece.trim_start().len());
    Some(start..start + trimmed.len())
}

/// A name for a pasted text: its first line, cut at a word when it is long.
pub fn title(text: &str) -> String {
    const LONGEST: usize = 60;
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    if line.chars().count() <= LONGEST {
        return line.trim_end_matches(['.', ':', ',', ';']).to_string();
    }
    let cut: String = line.chars().take(LONGEST).collect();
    let cut = cut.rfind(char::is_whitespace).map_or(cut.as_str(), |space| &cut[..space]);
    format!("{}\u{2026}", cut.trim_end_matches(|last: char| !last.is_alphanumeric()))
}

/// A guess at how long a sentence takes to say at normal speed, before it has been spoken:
/// 57 ms a character, which is what a page of prose came to (docs/results/speech-engines.md).
pub fn estimated_ms(sentence: &str) -> u32 {
    u32::try_from(sentence.chars().count()).unwrap_or(u32::MAX).saturating_mul(57)
}

/// Where byte `at` of `text` is when the text is counted as JavaScript counts it, in
/// UTF-16 units. `at` past the end, or inside a character, counts to the nearest
/// character boundary before it.
pub fn utf16_offset(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    text[..at].encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(passage: &Passage) -> Vec<(usize, &str)> {
        passage.sentences().iter().map(|s| (s.paragraph, passage.sentence_text(s))).collect()
    }

    #[test]
    fn splits_paragraphs_at_blank_lines_and_sentences_inside_them() {
        let passage = Passage::from_plain_text("One. Two!\nStill two?\n\n  \nThree.\n", "en");
        assert_eq!(pieces(&passage), [(0, "One."), (0, "Two!"), (0, "Still two?"), (1, "Three.")]);
    }

    #[test]
    fn does_not_split_at_an_abbreviation_or_a_decimal() {
        let passage = Passage::from_plain_text("Dr. Jones paid 3.50 pounds. Mr. Smith did not.", "en");
        assert_eq!(pieces(&passage), [(0, "Dr. Jones paid 3.50 pounds."), (0, "Mr. Smith did not.")]);
    }

    #[test]
    fn ranges_point_into_the_original_text() {
        let text = "  Первое предложение. Second one, with ünïcödé.  ";
        let passage = Passage::from_plain_text(text, "en");
        for sentence in passage.sentences() {
            let piece = &text[sentence.range.clone()];
            assert_eq!(piece, piece.trim());
            assert!(!piece.is_empty());
        }
        assert_eq!(passage.sentences().len(), 2);
    }

    #[test]
    fn nothing_to_read() {
        assert!(Passage::from_plain_text("", "en").is_empty());
        assert!(Passage::from_plain_text(" \n\n\t\n", "en").is_empty());
    }

    #[test]
    fn windows_line_endings() {
        let passage = Passage::from_plain_text("One.\r\n\r\nTwo.\r\n", "en");
        assert_eq!(pieces(&passage), [(0, "One."), (1, "Two.")]);
    }

    #[test]
    fn a_place_in_bytes_becomes_a_place_as_javascript_counts() {
        let text = "caf\u{e9} \u{1f600} ok";
        assert_eq!(utf16_offset(text, 0), 0);
        assert_eq!(utf16_offset(text, text.find("ok").unwrap()), 8);
        assert_eq!(utf16_offset(text, 4), 3, "inside the two bytes of the accented letter");
        assert_eq!(utf16_offset(text, 999), 10);
    }

    #[test]
    fn longer_sentences_are_guessed_to_take_longer() {
        assert_eq!(estimated_ms(""), 0);
        assert!(estimated_ms("A much longer sentence than that.") > estimated_ms("Short."));
    }

    #[test]
    fn the_title_is_the_first_line_that_has_words() {
        assert_eq!(
            title("\n\n  The Lighthouse Keeper\u{2019}s Notebook \n\nThe lighthouse at the end."),
            "The Lighthouse Keeper\u{2019}s Notebook"
        );
        assert_eq!(title("Short sentence. And more."), "Short sentence. And more");
        assert_eq!(title(""), "");
    }

    #[test]
    fn a_long_first_line_is_cut_at_a_word() {
        let long = "When the harbour board finally voted to sell the tower, in the spring of 1987, the price was high.";
        let cut = title(long);
        assert_eq!(cut, "When the harbour board finally voted to sell the tower, in\u{2026}");
        assert!(cut.chars().count() <= 61);
    }
}
