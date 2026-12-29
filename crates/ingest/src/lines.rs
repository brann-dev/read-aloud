//! Putting lines together again that a format broke: hard-wrapped text, and PDF.

use std::collections::HashSet;

/// The words of a document, to tell a word broken over two lines from one with a hyphen of
/// its own: `exam-` / `ple` against `well-` / `known`. Nothing else in the file tells them apart.
#[derive(Debug, Default)]
pub struct Words(HashSet<String>);

impl Words {
    /// Every word that stands whole on one of the lines. The two halves of a word broken
    /// at a line's end are not counted, or each would vouch for itself.
    pub fn of<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let mut known = HashSet::new();
        let mut broken = false;
        for line in lines {
            let mut words = line.split(|sign: char| !is_word_sign(sign)).filter(|word| !word.is_empty());
            if broken {
                words.next();
            }
            for word in words {
                if !word.ends_with('-') {
                    known.insert(word.trim_matches(['-', '\'', '\u{2019}']).to_lowercase());
                }
            }
            broken = ends_in_hyphen(line.trim_end());
        }
        Self(known)
    }

    fn has(&self, word: &str) -> bool {
        self.0.contains(&word.to_lowercase())
    }

    /// Adds the next line to a paragraph.
    pub fn join(&self, paragraph: &mut String, line: &str) {
        let line = line.trim();
        let kept = paragraph.trim_end().len();
        paragraph.truncate(kept);
        if paragraph.is_empty() || line.is_empty() {
            paragraph.push_str(line);
        } else if ends_in_hyphen(paragraph) && line.starts_with(char::is_alphabetic) {
            self.join_at_hyphen(paragraph, line);
        } else if (paragraph.ends_with(['\u{2014}', '\u{2013}']) && !paragraph.ends_with(" \u{2013}"))
            || paragraph.ends_with("--")
            || (ends_in_hyphen(paragraph) && line.starts_with(|sign: char| sign.is_ascii_digit()))
            || paragraph
                .strip_suffix('-')
                .is_some_and(|before| before.ends_with(|sign: char| sign.is_ascii_digit()))
        {
            paragraph.push_str(line);
        } else {
            paragraph.push(' ');
            paragraph.push_str(line);
        }
    }

    fn join_at_hyphen(&self, paragraph: &mut String, line: &str) {
        let second: String = line.chars().take_while(|sign| is_word_sign(*sign)).collect();
        if matches!(second.as_str(), "and" | "or" | "to") {
            // "long- or short-term"
            paragraph.push(' ');
        } else if !self.keeps_hyphen(&paragraph[..paragraph.len() - 1], &second) {
            paragraph.pop();
        }
        paragraph.push_str(line);
    }

    /// True when the hyphen between `before` (the paragraph so far) and `second` is the
    /// word's own. The document decides: it has the word elsewhere, with or without the
    /// hyphen, or has both halves as words. When it says nothing the hyphen was the line's.
    fn keeps_hyphen(&self, before: &str, second: &str) -> bool {
        let start = before
            .rfind(|sign: char| !is_word_sign(sign))
            .map_or(0, |at| at + before[at..].chars().next().map_or(0, char::len_utf8));
        let compound = &before[start..];
        let first = compound.rsplit('-').next().unwrap_or(compound);
        let second_word = second.split('-').next().unwrap_or(second);
        if second.starts_with(char::is_uppercase) {
            // "Anglo-Saxon"; but a line of capitals can break a word like any other.
            return !first.chars().all(char::is_uppercase) || self.has(&format!("{compound}-{second}"));
        }
        if self.has(&format!("{first}{second_word}")) {
            return false;
        }
        self.has(&format!("{compound}-{second}"))
            || (self.has(first) && self.has(second_word))
            || (second_word.chars().count() > 3 && BEGINS_COMPOUNDS.contains(&first.to_lowercase().as_str()))
    }
}

/// Words that stand in front of a hyphen far more often than they begin a longer word.
const BEGINS_COMPOUNDS: [&str; 14] = [
    "end", "first", "five", "high", "long", "old", "one", "second", "self", "state", "third", "three", "two",
    "well",
];

fn is_word_sign(sign: char) -> bool {
    sign.is_alphabetic() || matches!(sign, '-' | '\'' | '\u{2019}')
}

/// True when the text ends in a letter and one hyphen.
pub fn ends_in_hyphen(text: &str) -> bool {
    text.strip_suffix('-').is_some_and(|before| before.ends_with(char::is_alphabetic))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(document: &str) -> String {
        let words = Words::of(document.lines());
        let mut paragraph = String::new();
        for line in document.lines() {
            words.join(&mut paragraph, line);
        }
        paragraph
    }

    #[test]
    fn a_word_broken_over_two_lines_is_whole_again() {
        assert_eq!(
            joined("We present a frame-\nwork to ease the train-\ning."),
            "We present a framework to ease the training."
        );
    }

    #[test]
    fn a_word_with_a_hyphen_of_its_own_keeps_it() {
        assert_eq!(
            joined("A high-\nlevel view. The level is high."),
            "A high-level view. The level is high."
        );
        assert_eq!(joined("A so-\ncalled plan, a so-called plan."), "A so-called plan, a so-called plan.");
        assert_eq!(joined("The Anglo-\nSaxon kings"), "The Anglo-Saxon kings");
    }

    #[test]
    fn a_first_half_that_is_a_word_by_itself_keeps_its_hyphen() {
        assert_eq!(
            joined("A well-\nknown story of self-\nesteem and high-\nest hopes."),
            "A well-known story of self-esteem and highest hopes."
        );
    }

    #[test]
    fn a_word_the_document_has_whole_elsewhere_is_joined() {
        assert_eq!(
            joined("an-\nother day. An other thing, another day."),
            "another day. An other thing, another day."
        );
    }

    #[test]
    fn a_hyphen_left_hanging_on_purpose_stays_apart() {
        assert_eq!(joined("characterised as long-\nor short-term"), "characterised as long- or short-term");
    }

    #[test]
    fn a_dash_at_a_line_end_takes_no_space() {
        assert_eq!(
            joined("the sea\u{2014}\nand the sky--\nboth grey"),
            "the sea\u{2014}and the sky--both grey"
        );
    }

    #[test]
    fn capitals_broken_over_two_lines_are_joined() {
        assert_eq!(joined("THE RISK MAN-\nAGEMENT PLAN"), "THE RISK MANAGEMENT PLAN");
    }

    #[test]
    fn other_lines_are_joined_with_one_space() {
        assert_eq!(
            joined("One line \n  and another.\nPages 12-\n14, a 34-\nlayer cake of the mid-\n1980s."),
            "One line and another. Pages 12-14, a 34-layer cake of the mid-1980s."
        );
    }
}
