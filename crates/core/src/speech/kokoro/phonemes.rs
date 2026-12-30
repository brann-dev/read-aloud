//! From a sentence to the numbers Kokoro reads.
//!
//! The sounds come from `misaki-rs`, a Rust port of the phonemizer Kokoro was trained
//! with. Every sound is one character, and every character has a number in Kokoro's
//! table (`vocab.json`). What is kept beside the numbers is which of them belong to which
//! word of the text, so that the words can be timed afterwards.

use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};

use misaki_rs::{Fallback, G2P, Language, MToken};

use crate::speech::{Accent, SpeechError};

/// Kokoro takes at most 510 sounds at a time, and begins to rush well below that: with more
/// than 400, by its maker's own word.
const LONGEST: usize = 380;
/// Kokoro says a few words alone in another way than it says them in a sentence: slower,
/// higher and louder. From about here on the difference is small
/// (docs/results/speech-engines.md). It is about ten words.
const SHORTEST: usize = 50;
/// So a sentence, or what is left of one, is not cut when it has no more than this.
pub(crate) const UNCUT: usize = 2 * SHORTEST;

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
    pub kind: BreakKind,
}

/// What a reader would do at a break, the best place for a cut first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BreakKind {
    /// Pause: there is a comma, a full stop or the like.
    Pause,
    /// Take a breath, if one is needed: before "and", "which" or "before".
    Breath,
    /// Read on.
    None,
}

/// How many sounds the next piece of a sentence may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Room {
    /// With less, what comes after it would be late.
    pub least: usize,
    /// So many are well.
    pub well: usize,
    /// And so many will do, where that saves a cut in a place without a pause.
    pub at_most: usize,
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
        // Of the last token that has a sound: whether a reader pauses after it, whether it is a
        // mark that belongs to what follows, and whether it is a word like "and" that does.
        let (mut after_pause, mut after_opening, mut after_joint) = (false, false, false);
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
            match &token.phonemes {
                Some(sounds) => {
                    out.tokens.extend(sounds.chars().filter_map(|sound| self.table.get(&sound).copied()))
                }
                None if is_word => out.skipped.push(token.text.clone()),
                None => {}
            }
            let end = out.tokens.len();
            if end > start {
                let mark = if is_word { Mark::None } else { Mark::of(token) };
                let is_joint = is_word && is_joint(token);
                // Any other mark belongs to the word before it.
                if start > 0 && !after_opening && (is_word || mark == Mark::Opens) {
                    let kind = if after_pause {
                        BreakKind::Pause
                    } else if mark == Mark::Opens || (is_joint && !after_joint) {
                        BreakKind::Breath
                    } else {
                        BreakKind::None
                    };
                    out.breaks.push(Break { at: start, kind });
                }
                after_pause = mark == Mark::Pause || (mark == Mark::Closes && after_pause);
                after_opening = mark == Mark::Opens;
                after_joint = is_joint;
            }
            if is_word
                && end > start
                && let Some(place) = place
            {
                out.words.push(Word { text: place, tokens: start..end });
            }
            if !token.whitespace.is_empty() && end > 0 && out.tokens.last() != Some(&self.space) {
                out.tokens.push(self.space);
            }
        }
        while out.tokens.last() == Some(&self.space) {
            out.tokens.pop();
        }
        out
    }
}

/// What a punctuation mark does to the voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Pause,
    /// A quotation or a bracket begins: the mark belongs to what comes after it.
    Opens,
    /// A quotation ends. A reader pauses there only for the comma in it.
    Closes,
    None,
}

impl Mark {
    fn of(token: &MToken) -> Self {
        match token.phonemes.as_ref().and_then(|sounds| sounds.chars().next_back()) {
            Some(',' | '.' | ';' | ':' | '!' | '?' | '\u{2014}' | '\u{2026}' | ')') => Self::Pause,
            Some('\u{201c}' | '(') => Self::Opens,
            Some('\u{201d}' | '"') => Self::Closes,
            _ => Self::None,
        }
    }
}

/// Whether a phrase begins with this word, by the kind the phonemizer takes it for: "and",
/// "which", "before", "to". Not "of", which hangs on the word before it.
fn is_joint(token: &MToken) -> bool {
    matches!(token.tag.as_str(), "CC" | "IN" | "TO" | "WDT" | "WP" | "WP$" | "WRB")
        && !token.text.eq_ignore_ascii_case("of")
}

/// The sounds from `start` on that are to be spoken next: all that are left if there is room
/// for them. If not, it ends at a pause where there is one, or else where a reader could take a
/// breath, or else between words. Neither it nor what it leaves is shorter than [`SHORTEST`].
pub(crate) fn next_piece(sentence: &Phonemized, start: usize, room: Room) -> Range<usize> {
    let end = sentence.tokens.len();
    let least = room.least.clamp(SHORTEST, LONGEST);
    let well = room.well.clamp(least, LONGEST);
    let at_most = room.at_most.clamp(well, LONGEST);
    if end <= start + well.max(UNCUT) {
        return start..end;
    }
    let cuts = |sounds: RangeInclusive<usize>| {
        sentence
            .breaks
            .iter()
            .filter(move |cut| cut.at + SHORTEST <= end && sounds.contains(&cut.at.saturating_sub(start)))
    };
    let of = |kind: BreakKind| move |cut: &&Break| cut.kind == kind;
    if let Some(cut) = cuts(least..=well).rfind(of(BreakKind::Pause)) {
        return start..cut.at;
    }
    if end <= start + at_most {
        return start..end;
    }
    let cut = [BreakKind::Pause, BreakKind::Breath, BreakKind::None]
        .into_iter()
        .find_map(|kind| {
            cuts(least..=well).rfind(of(kind)).or_else(|| cuts(well + 1..=at_most).find(of(kind)))
        })
        // Later than it should be, and still not in the middle of a word.
        .or_else(|| cuts(at_most + 1..=LONGEST).next());
    start..cut.map_or(end.min(start + LONGEST), |cut| cut.at)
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

    /// The kinds of the breaks, each with the word that comes after it.
    fn breaks(text: &str) -> Vec<(String, BreakKind)> {
        let spoken = phonemizer().phonemize(text, Accent::American).expect("plain English");
        let word_after = |at: usize| {
            spoken
                .words
                .iter()
                .find(|word| word.tokens.start >= at)
                .map(|word| text[word.text.clone()].to_string())
        };
        spoken.breaks.iter().filter_map(|cut| Some((word_after(cut.at)?, cut.kind))).collect()
    }

    fn after(kind: BreakKind, breaks: &[(String, BreakKind)]) -> Vec<&str> {
        breaks.iter().filter(|(_, found)| *found == kind).map(|(word, _)| word.as_str()).collect()
    }

    #[test]
    fn a_reader_pauses_at_a_mark_and_takes_a_breath_before_a_phrase() {
        let found = breaks(
            "She knew that the man, who had come about the end of the lease, would go and that he knew.",
        );
        assert_eq!(after(BreakKind::Pause, &found), ["who", "would"]);
        assert_eq!(
            after(BreakKind::Breath, &found),
            ["that", "about", "and"],
            "neither before 'of' nor between 'and' and 'that'"
        );
        assert_eq!(found.len(), 19, "one before each word but the first");
    }

    #[test]
    fn a_mark_stays_with_the_words_it_belongs_to() {
        let text = "\u{201c}Well,\u{201d} he said, \u{201c}the \u{201c}old\u{201d} house (the red one) went.\u{201d}";
        let found = breaks(text);
        assert_eq!(after(BreakKind::Pause, &found), ["he", "the", "went"]);
        assert_eq!(after(BreakKind::Breath, &found), ["old", "the"], "before the marks, not after them");
        let spoken = phonemizer().phonemize(text, Accent::American).expect("plain English");
        for cut in &spoken.breaks {
            assert!(![3, 4, 13, 15].contains(&spoken.tokens[cut.at]), "a piece begins with a mark that ends");
            assert!(![12, 14].contains(&spoken.tokens[cut.at - 1]), "a piece ends with a mark that begins");
        }
    }

    /// A sentence of words of five sounds and a space, with these before some of its words.
    fn sentence(words: usize, kind_before: impl Fn(usize) -> BreakKind) -> Phonemized {
        let mut sentence = Phonemized::default();
        for word in 0..words {
            if word > 0 {
                sentence.tokens.push(16);
                sentence.breaks.push(Break { at: sentence.tokens.len(), kind: kind_before(word) });
            }
            sentence.tokens.extend([50, 51, 52, 53, 54]);
        }
        sentence
    }

    fn every(count: usize, kind: BreakKind) -> impl Fn(usize) -> BreakKind {
        move |word| if word % count == 0 { kind } else { BreakKind::None }
    }

    fn pieces(sentence: &Phonemized, room: Room) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut start = 0;
        while start < sentence.tokens.len() {
            let piece = next_piece(sentence, start, room);
            assert!(piece.start == start && piece.end > start && piece.len() <= LONGEST, "{piece:?}");
            let between_words = sentence.breaks.iter().any(|cut| cut.at == piece.end);
            let is_last = piece.end == sentence.tokens.len();
            assert!(between_words || is_last || sentence.breaks.is_empty(), "{piece:?} ends in a word");
            start = piece.end;
            found.push(piece);
        }
        found
    }

    const HURRY: Room = Room { least: 0, well: 60, at_most: 90 };
    const ALL: Room = Room { least: 0, well: usize::MAX, at_most: usize::MAX };

    #[test]
    fn a_sentence_there_is_room_for_is_one_piece_whatever_is_in_it() {
        let sentence = sentence(60, every(7, BreakKind::Pause));
        assert_eq!(pieces(&sentence, ALL), [0..sentence.tokens.len()]);
        assert!(pieces(&Phonemized::default(), ALL).is_empty());
    }

    #[test]
    fn a_long_sentence_is_cut_at_pauses_and_nothing_is_lost() {
        let sentence = sentence(400, every(9, BreakKind::Pause));
        for room in [ALL, HURRY] {
            let cut = pieces(&sentence, room);
            assert!(cut.len() > 1);
            assert_eq!(cut.last().map(|piece| piece.end), Some(sentence.tokens.len()));
            for piece in &cut[..cut.len() - 1] {
                assert_eq!(piece.end % (9 * 6), 0, "a piece should end at a pause");
                assert!(piece.len() <= room.well);
            }
        }
    }

    #[test]
    fn the_last_pause_there_is_time_for_ends_the_piece_or_else_the_next_one() {
        let sentence = |at: &'static [usize]| {
            sentence(100, move |word| if at.contains(&word) { BreakKind::Pause } else { BreakKind::Breath })
        };
        assert_eq!(next_piece(&sentence(&[7, 9, 10, 14]), 0, HURRY), 0..60);
        assert_eq!(next_piece(&sentence(&[5, 13]), 0, HURRY), 0..78, "the pause at 30 is too early");
        assert_eq!(next_piece(&sentence(&[5, 16]), 0, HURRY), 0..60, "and the one at 96 too late");
        assert_eq!(next_piece(&sentence(&[7, 9, 10, 19]), 60, HURRY), 60..114, "counted from the last cut");
    }

    #[test]
    fn a_pause_is_too_early_when_what_comes_after_it_would_be_late() {
        let sentence =
            sentence(100, |word| if [10, 14].contains(&word) { BreakKind::Pause } else { BreakKind::None });
        assert_eq!(next_piece(&sentence, 0, HURRY), 0..60);
        assert_eq!(next_piece(&sentence, 0, Room { least: 70, ..HURRY }), 0..84);
        assert_eq!(next_piece(&sentence, 0, Room { least: 85, ..HURRY }), 0..90, "and then there is none");
    }

    #[test]
    fn a_long_word_is_said_to_its_end() {
        let mut sentence = Phonemized { tokens: vec![50; 300], ..Phonemized::default() };
        sentence.breaks.push(Break { at: 130, kind: BreakKind::None });
        assert_eq!(pieces(&sentence, HURRY), [0..130, 130..300]);
    }

    #[test]
    fn without_a_pause_it_ends_where_a_reader_could_breathe_or_else_between_words() {
        assert_eq!(next_piece(&sentence(100, every(9, BreakKind::Breath)), 0, HURRY), 0..54);
        assert_eq!(next_piece(&sentence(100, every(13, BreakKind::Breath)), 0, HURRY), 0..78);
        assert_eq!(next_piece(&sentence(100, every(99, BreakKind::Breath)), 0, HURRY), 0..60);
    }

    #[test]
    fn what_is_little_more_than_there_is_time_for_is_not_cut_where_nobody_pauses() {
        let room = Room { least: 0, well: 110, at_most: 150 };
        let sentence = |kind| sentence(21, every(10, kind));
        assert_eq!(next_piece(&sentence(BreakKind::Breath), 0, room), 0..125);
        assert_eq!(next_piece(&sentence(BreakKind::Pause), 0, room), 0..60);
    }

    #[test]
    fn no_piece_is_too_short_to_sound_natural_however_great_the_hurry() {
        let no_time = Room { least: 0, well: 0, at_most: 0 };
        for words in 1..150 {
            for kinds in [BreakKind::Pause, BreakKind::Breath, BreakKind::None] {
                let sentence = sentence(words, every(2, kinds));
                let cut = pieces(&sentence, no_time);
                assert!(cut.len() == 1 || cut.iter().all(|piece| piece.len() >= SHORTEST), "{cut:?}");
                // Longer by a word at most than what is never cut.
                assert!(cut.iter().all(|piece| piece.len() <= UNCUT + 6), "{cut:?}");
            }
        }
    }

    #[test]
    fn one_endless_word_is_still_cut() {
        let sentence = Phonemized { tokens: vec![50; 2000], ..Phonemized::default() };
        for room in [ALL, HURRY] {
            assert_eq!(pieces(&sentence, room).iter().map(Range::len).sum::<usize>(), 2000);
        }
    }
}
