//! How a document is cut into the pieces that a phone plays one after another.
//!
//! A phone's browser plays files, and the pause between two of them is not quite the same each
//! time. So a piece ends where a paragraph does. It goes by guessed lengths only, and is the
//! same for every voice and speed.

use std::ops::Range;

use crate::opened::Length;

/// Pieces are at least this long, as a guess at normal speed. Chrome on Android takes a file
/// of five seconds or less for a passing sound, and does not keep the lock screen's buttons
/// for it: at twice the speed this is eight, and a quick voice may take a quarter off.
const SHORTEST_MS: u32 = 16_000;
/// A paragraph longer than this is cut between two of its sentences: nothing of a piece can be
/// heard before all of it has been spoken.
const LONG_MS: u32 = 30_000;

/// The pieces as ranges of sentences, which are counted through the whole document. No piece
/// goes over the end of a chapter; a chapter shorter than a piece is one all the same.
pub fn cut(sentences: &[Length]) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut first = 0;
    for chapter in sentences.chunk_by(|one, next| one.chapter == next.chapter) {
        cut_chapter(chapter, first, &mut pieces);
        first += chapter.len();
    }
    pieces
}

fn cut_chapter(sentences: &[Length], offset: usize, pieces: &mut Vec<Range<usize>>) {
    let before = pieces.len();
    // How much of its paragraph comes after each sentence.
    let mut left = vec![0_u32; sentences.len()];
    for at in (1..sentences.len()).rev() {
        if sentences[at].paragraph == sentences[at - 1].paragraph {
            left[at - 1] = left[at].saturating_add(sentences[at].estimated_ms);
        }
    }
    let mut start = 0;
    let mut length = 0_u32;
    for (at, sentence) in sentences.iter().enumerate() {
        length = length.saturating_add(sentence.estimated_ms);
        let ends_paragraph = left[at] == 0;
        if length >= SHORTEST_MS && (ends_paragraph || (length >= LONG_MS && left[at] >= SHORTEST_MS)) {
            pieces.push(offset + start..offset + at + 1);
            start = at + 1;
            length = 0;
        }
    }
    if start < sentences.len() {
        let end = offset + sentences.len();
        // What is left at the end is too short for a piece of its own.
        match pieces[before..].last_mut() {
            Some(last) => last.end = end,
            None => pieces.push(offset + start..end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chapters of paragraphs of sentences, each by its length in seconds.
    fn sentences(chapters: &[&[&[u32]]]) -> Vec<Length> {
        let mut all = Vec::new();
        for (chapter, paragraphs) in chapters.iter().enumerate() {
            for (paragraph, lengths) in paragraphs.iter().enumerate() {
                all.extend(lengths.iter().map(|length| Length {
                    chapter,
                    paragraph,
                    estimated_ms: length * 1000,
                }));
            }
        }
        all
    }

    #[test]
    fn paragraphs_are_joined_until_there_is_enough_of_them() {
        let book = sentences(&[&[&[1], &[4, 4], &[3, 5], &[20], &[6, 6], &[2], &[9]]]);
        assert_eq!(cut(&book), [0..5, 5..6, 6..10]);
    }

    #[test]
    fn what_is_left_at_the_end_of_a_chapter_goes_with_the_piece_before_it() {
        let book = sentences(&[&[&[17], &[17], &[2]], &[&[3]], &[&[18]]]);
        assert_eq!(cut(&book), [0..1, 1..3, 3..4, 4..5], "and never into another chapter");
    }

    #[test]
    fn a_long_paragraph_is_cut_between_its_sentences_and_leaves_no_crumb() {
        let long = sentences(&[&[&[10, 10, 10, 10, 10, 10, 10], &[20]]]);
        assert_eq!(cut(&long), [0..3, 3..7, 7..8], "ten seconds are not left over alone");
        let one = sentences(&[&[&[90], &[20]]]);
        assert_eq!(cut(&one), [0..1, 1..2], "a sentence is never cut");
    }

    #[test]
    fn every_sentence_is_in_one_piece_and_only_a_short_chapter_makes_a_short_one() {
        // Made up as it comes, and the same every time.
        let mut seed = 7_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % below
        };
        let mut all = Vec::new();
        for chapter in 0..40 {
            for paragraph in 0..next(30) as usize {
                for _ in 0..=next(12) {
                    all.push(Length { chapter, paragraph, estimated_ms: 300 + next(12_000) });
                }
            }
        }
        let pieces = cut(&all);
        assert_eq!(pieces.first().map(|piece| piece.start), Some(0));
        assert_eq!(pieces.last().map(|piece| piece.end), Some(all.len()));
        assert!(pieces.windows(2).all(|two| two[0].end == two[1].start));
        for piece in &pieces {
            let inside = &all[piece.clone()];
            assert!(inside.iter().all(|sentence| sentence.chapter == inside[0].chapter));
            let length: u32 = inside.iter().map(|sentence| sentence.estimated_ms).sum();
            let whole_chapter =
                all.iter().filter(|one| one.chapter == inside[0].chapter).count() == inside.len();
            assert!(length >= SHORTEST_MS || whole_chapter, "{length} ms");
            assert!(length < 2 * LONG_MS + 2 * SHORTEST_MS, "{length} ms");
        }
        assert!(cut(&[]).is_empty());
    }
}
