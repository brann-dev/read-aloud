//! Laying the sounds of the words along the sound of the sentence.

use std::ops::Range;

use crate::network::{Fits, PAUSE};

/// A pause that nobody wrote has to be worth this much.
const PAUSE_COSTS: f32 = 2.0;
const NEVER: f32 = f32::NEG_INFINITY;

/// A place in the row of everything that is said: a sound, or a pause that may be left out.
struct Place {
    sound: u8,
    is_pause: bool,
}

/// The steps that each word takes in the way through that fits best. Every sound takes one at least,
/// so where there are fewer steps than sounds the words share what there is.
///
/// Where the sentence is not whole, the way may end at any place, and the words that it has not come to
/// are not among those that are returned.
pub(crate) fn best(fits: &Fits, words: &[Vec<u8>], is_whole: bool) -> Vec<Range<usize>> {
    let mut places = vec![Place { sound: PAUSE, is_pause: true }];
    let mut of_words = Vec::with_capacity(words.len());
    for word in words {
        let first = places.len();
        places.extend(word.iter().map(|sound| Place { sound: *sound, is_pause: false }));
        of_words.push(first..places.len());
        places.push(Place { sound: PAUSE, is_pause: true });
    }
    let sounds: usize = words.iter().map(Vec::len).sum();
    if fits.len() < sounds && is_whole {
        let share = |word: usize| fits.len() * word / words.len();
        return (0..words.len()).map(|word| share(word)..share(word + 1)).collect();
    }

    // For each step and place the best way to be there, and how many places back it came from.
    let mut value = vec![NEVER; places.len()];
    let mut from = vec![0_u8; places.len() * fits.len()];
    let fit = |step: usize, place: usize| fits.of(step, places[place].sound);
    value[0] = fit(0, 0);
    value[1] = fit(0, 1);
    for step in 1..fits.len() {
        // From the last place on, so that what is read is still that of the step before.
        for place in (0..places.len()).rev() {
            let enters = if places[place].is_pause { PAUSE_COSTS } else { 0.0 };
            let mut best = (value[place], 0);
            if place >= 1 && value[place - 1] - enters > best.0 {
                best = (value[place - 1] - enters, 1);
            }
            if place >= 2 && places[place - 1].is_pause && value[place - 2] > best.0 {
                best = (value[place - 2], 2);
            }
            value[place] = if best.0 == NEVER { NEVER } else { best.0 + fit(step, place) };
            from[step * places.len() + place] = best.1;
        }
    }

    let last = places.len() - 1;
    let better = |one: usize, other: usize| if value[other] > value[one] { other } else { one };
    let mut place = if is_whole { better(last, last - 1) } else { (0..places.len()).fold(0, better) };
    let mut taken: Vec<Range<usize>> = vec![0..0; places.len()];
    for step in (0..fits.len()).rev() {
        let range = &mut taken[place];
        let end = if range.start == range.end { step + 1 } else { range.end };
        *range = step..end;
        place -= usize::from(from[step * places.len() + place]);
    }
    let times = of_words.into_iter().map(|places| taken[places.start].start..taken[places.end - 1].end);
    // A word that is not said to its end is not said.
    times.take_while(|steps| is_whole || steps.end > steps.start).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What fits best at each step, by its letter: `.` for a pause.
    fn heard(letters: &str) -> Fits {
        let rows = letters.bytes().map(|letter| {
            let mut row = vec![-6.0; 27];
            row[usize::from(if letter == b'.' { 0 } else { letter - b'a' + 1 })] = -0.1;
            row
        });
        Fits::from_rows(rows.collect())
    }

    fn word(letters: &str) -> Vec<u8> {
        letters.bytes().map(|letter| letter - b'a' + 1).collect()
    }

    #[test]
    fn words_are_found_where_their_sounds_are() {
        let found = best(&heard("..aabbb...ccd.."), &[word("ab"), word("cd")], true);
        assert_eq!(found, [2..7, 10..13]);
    }

    #[test]
    fn without_a_pause_one_word_begins_where_the_other_ends() {
        assert_eq!(best(&heard("aabbccdd"), &[word("ab"), word("cd")], true), [0..4, 4..8]);
        // One step of something quiet is no pause, but a sound that is hard to hear.
        assert_eq!(best(&heard("aabb.ccdd"), &[word("ab"), word("cd")], true).len(), 2);
    }

    #[test]
    fn a_sound_that_is_not_heard_still_has_its_place() {
        let found = best(&heard("aaaccc"), &[word("ab"), word("c")], true);
        assert_eq!(found[0].start, 0);
        assert!(found[0].end == found[1].start && (3..=4).contains(&found[1].start), "{found:?}");
    }

    #[test]
    fn of_a_sentence_that_goes_on_there_are_the_words_that_were_said() {
        let words = [word("ab"), word("cd"), word("ef")];
        assert_eq!(best(&heard(".aabb..ccdd.."), &words, false), [1..5, 7..11]);
        assert_eq!(best(&heard("...."), &words, false), []);
        assert_eq!(best(&heard(".aabb..ccddeeff"), &words, false).len(), 3);
    }

    #[test]
    fn with_too_little_time_they_share_it() {
        assert_eq!(best(&heard("ab"), &[word("abc"), word("def")], true), [0..1, 1..2]);
    }
}
