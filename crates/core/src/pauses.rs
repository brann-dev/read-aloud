//! How long it is quiet between two sentences.
//!
//! The voice is quiet for about 0.4 s at a comma. If it were no longer between sentences, a page
//! would run together, and nobody would hear where a paragraph or a heading is. So the gap before a
//! sentence says what comes: one more, a new paragraph, a heading.
//!
//! A gap is no part of a sentence and nothing of an engine's. The same sentence is spoken and kept once
//! ([`crate::kept`]), whatever comes after it. Every engine leaves the same little quiet around what
//! it says ([`BEFORE_MS`], [`AFTER_MS`]), and whoever puts sentences in a row adds the rest of the
//! gap after each ([`after_each`]): the player, the pieces for a phone, the files that are saved.
//!
//! All of it is at normal speed. At another it is shorter or longer as everything else is
//! ([`crate::speech::Speed::shorten`]).

/// The quiet that is left at the beginning of a spoken sentence, whichever engine speaks.
pub const BEFORE_MS: u32 = 100;
/// The quiet that is left at the end of one.
pub const AFTER_MS: u32 = 300;

/// From the end of one sentence's sound to the start of the next one's, by what the next one is.
/// The owner chose these by ear, on a page with two headings (docs/results/speech-engines.md).
const TO_A_SENTENCE_MS: u32 = 450;
const TO_A_PARAGRAPH_MS: u32 = 900;
const FROM_A_HEADING_MS: u32 = 1100;
const TO_A_HEADING_MS: u32 = 1600;

/// Where a sentence stands in its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// By any number that is another one for the next chapter.
    pub chapter: usize,
    /// Counted in the chapter.
    pub paragraph: usize,
    /// Its paragraph is a heading.
    pub is_heading: bool,
    /// There is a letter or a digit in it. One of signs only ("* * *") is passed over by the voice.
    pub has_words: bool,
}

/// What is to be added after each sentence, for the gap before the next one that is heard. Nothing after
/// the last.
pub fn after_each(sentences: &[Standing]) -> Vec<u32> {
    let mut next: Option<Standing> = None;
    let mut pauses: Vec<u32> = (sentences.iter().rev())
        .map(|sentence| {
            let gap_ms = next.map_or(0, |next| gap_ms(*sentence, next));
            if sentence.has_words {
                next = Some(*sentence);
            }
            gap_ms.saturating_sub(BEFORE_MS + AFTER_MS)
        })
        .collect();
    pauses.reverse();
    pauses
}

fn gap_ms(one: Standing, next: Standing) -> u32 {
    let is_same_chapter = one.chapter == next.chapter;
    if is_same_chapter && one.paragraph == next.paragraph {
        TO_A_SENTENCE_MS
    } else if next.is_heading || !is_same_chapter {
        // Not every chapter begins with a heading, and it is a new chapter all the same.
        TO_A_HEADING_MS
    } else if one.is_heading {
        FROM_A_HEADING_MS
    } else {
        TO_A_PARAGRAPH_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Passage;

    /// The gaps between the sentences of these chapters, each a text and which of its paragraphs are
    /// headings, in milliseconds from sound to sound.
    fn gaps(chapters: &[(&str, &[usize])]) -> Vec<u32> {
        let mut sentences = Vec::new();
        for (number, (text, headings)) in chapters.iter().enumerate() {
            sentences.extend(Passage::from_plain_text(*text, "en").standings(number, headings));
        }
        let mut pauses = after_each(&sentences);
        assert_eq!(pauses.len(), sentences.len());
        assert!(pauses.pop().is_none_or(|last| last == 0), "nothing comes after the last one");
        pauses.into_iter().map(|pause| AFTER_MS + pause + BEFORE_MS).collect()
    }

    #[test]
    fn the_gap_before_a_sentence_says_what_it_is() {
        let page = "The Tea\n\nShe climbed. It was six.\n\nA boy came.\n\nThe Logbook\n\nShe wrote.";
        // One more sentence, a new paragraph, the first one under a heading, a heading.
        assert_eq!(gaps(&[(page, &[0, 3])]), [1100, 450, 900, 1600, 1100]);
        assert_eq!(gaps(&[(page, &[])]), [900, 450, 900, 900, 900], "nobody said that there are headings");
    }

    #[test]
    fn a_new_chapter_is_as_far_away_as_a_heading_with_a_heading_or_without() {
        let chapters: [(&str, &[usize]); 4] =
            [("One.", &[]), ("The Sea\n\nTwo.", &[0]), ("", &[]), ("Three. Four.", &[])];
        assert_eq!(gaps(&chapters), [1600, 1100, 1600, 450]);
    }

    #[test]
    fn a_heading_of_two_sentences_is_one_and_two_headings_are_two() {
        assert_eq!(gaps(&[("Chapter 4. The Stairs.\n\nHe fell.", &[0])]), [450, 1100]);
        assert_eq!(gaps(&[("Part One\n\nThe Lamp\n\nIt was lit.", &[0, 1])]), [1600, 1100]);
    }

    #[test]
    fn what_has_no_sound_does_not_take_the_gap_from_what_comes_after_it() {
        // The voice passes over the stars, and with them over the silence after them.
        assert_eq!(gaps(&[("One.\n\n* * *\n\nThe Lamp\n\nTwo.", &[2])])[0], 1600);
        assert_eq!(gaps(&[("One.\n\n* * *", &[])]), [400], "nothing more is heard");
        assert!(after_each(&[]).is_empty());
    }
}
