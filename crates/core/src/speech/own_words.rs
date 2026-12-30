//! Words that a person has said how to say: "Nguyen" like "win".
//!
//! They are typed as one would write them down for a friend, and never as phonetic signs. What the
//! spelling comes to is the engine's business (`kokoro::spelled`); here is which words of a text
//! are meant, so that everybody who needs to know that finds the same ones: the engine that says
//! them, and whoever keeps speech and has to know when it is out of date.

use std::ops::Range;
use std::sync::{Arc, PoisonError, RwLock};

/// A word or a name, and how it is said, both as they were typed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OwnWord {
    /// In small letters it is every way of writing the word; with a capital only that one, and
    /// that one all in capitals, so that "Reading" leaves "reading" alone.
    pub word: String,
    pub said: String,
}

/// More than this is no word, and not how one is said.
const LONGEST: usize = 60;

/// Why something cannot be a person's own word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotAWord {
    #[error("there is no word to say")]
    NoWord,
    #[error("there is no letter from a to z in how it is said, or a sign that is no letter")]
    NoSpelling,
    #[error("it is longer than a word")]
    TooLong,
}

impl OwnWord {
    /// With the white space at the ends, and all but one space inside, taken off.
    pub fn new(word: &str, said: &str) -> Result<Self, NotAWord> {
        let tidy = |typed: &str| typed.split_whitespace().collect::<Vec<_>>().join(" ");
        let (word, said) = (tidy(word), tidy(said));
        if !word.contains(char::is_alphanumeric) {
            return Err(NotAWord::NoWord);
        }
        let is_spelling =
            |sign: char| sign.is_ascii_alphabetic() || matches!(sign, ' ' | '-' | '\'' | '\u{2019}');
        if !said.contains(|sign: char| sign.is_ascii_alphabetic()) || !said.chars().all(is_spelling) {
            return Err(NotAWord::NoSpelling);
        }
        if word.chars().count() > LONGEST || said.chars().count() > LONGEST {
            return Err(NotAWord::TooLong);
        }
        Ok(Self { word, said })
    }

    /// Where the word is in a text, by itself or with "'s" after it, which is not counted.
    pub fn places_in(&self, text: &str) -> Vec<Range<usize>> {
        let any_case = !self.word.contains(char::is_uppercase);
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(sign) = text[from..].chars().next() {
            let end = begins_here(&text[..from])
                .then(|| self.match_at(&text[from..], any_case))
                .flatten()
                .map(|length| from + length);
            match end.filter(|end| ends_here(&text[*end..])) {
                Some(end) => {
                    found.push(from..end);
                    from = end;
                }
                None => from += sign.len_utf8(),
            }
        }
        found
    }

    /// How long the word is that the text begins with, if it is this one.
    fn match_at(&self, text: &str, any_case: bool) -> Option<usize> {
        // Of a word with a capital, "NGUYEN" is the same one in a heading.
        let as_typed = follow(text, &self.word, any_case);
        let is_name = self.word.chars().filter(|sign| sign.is_uppercase()).count() == 1;
        as_typed.or_else(|| {
            let length = follow(text, &self.word, is_name)?;
            (!text[..length].contains(char::is_lowercase)).then_some(length)
        })
    }
}

/// How much of `text` it takes to have `word`, with a run of white space for each space.
fn follow(text: &str, word: &str, any_case: bool) -> Option<usize> {
    let mut signs = text.char_indices().peekable();
    for wanted in word.chars() {
        if wanted == ' ' {
            signs.next_if(|(_, sign)| sign.is_whitespace())?;
            while signs.next_if(|(_, sign)| sign.is_whitespace()).is_some() {}
            continue;
        }
        let is_it = |sign: char| {
            straight(sign) == straight(wanted) || (any_case && sign.to_lowercase().eq(wanted.to_lowercase()))
        };
        signs.next_if(|(_, sign)| is_it(*sign))?;
    }
    Some(signs.peek().map_or(text.len(), |(at, _)| *at))
}

fn straight(sign: char) -> char {
    if sign == '\u{2019}' { '\'' } else { sign }
}

/// Whether a word can begin where this is before it. In "d'al" none does, and in "'al" one.
fn begins_here(before: &str) -> bool {
    let mut signs = before.chars().rev().map(straight);
    match signs.next() {
        Some('\'') => signs.next().is_none_or(|sign| !sign.is_alphanumeric()),
        last => last.is_none_or(|sign| !sign.is_alphanumeric()),
    }
}

/// Whether a word is over where this comes after it: "Nguyen's" and "Nguyens'" are not alike.
fn ends_here(after: &str) -> bool {
    let mut signs = after.chars().map(straight);
    match signs.next() {
        Some('\'') => match signs.next() {
            Some('s' | 'S') => signs.next().is_none_or(|sign| !sign.is_alphanumeric()),
            next => next.is_none_or(|sign| !sign.is_alphanumeric()),
        },
        next => next.is_none_or(|sign| !sign.is_alphanumeric()),
    }
}

/// The person's list as it is now, for all who read by it.
#[derive(Debug, Default)]
pub struct OwnWords {
    list: RwLock<Arc<[OwnWord]>>,
}

impl OwnWords {
    /// The longer ones come first, so that "New York" is not said as "York".
    pub fn set(&self, mut words: Vec<OwnWord>) {
        words.sort_by(|one, other| {
            (other.word.len(), &one.word, &one.said).cmp(&(one.word.len(), &other.word, &other.said))
        });
        *self.list.write().unwrap_or_else(PoisonError::into_inner) = words.into();
    }

    pub fn list(&self) -> Arc<[OwnWord]> {
        self.list.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// What of the list decides how a text is said: the same for two lists that say it alike, and
    /// empty when none of the words is in it.
    pub fn manner(&self, text: &str) -> String {
        let list = self.list();
        // A chapter is long, and most words of the list are in no given one.
        let small = text.to_lowercase();
        let is_there = |own: &&OwnWord| {
            let first = own.word.split([' ', '\'', '\u{2019}']).next().unwrap_or_default();
            small.contains(&first.to_lowercase()) && !own.places_in(text).is_empty()
        };
        list.iter().filter(is_there).map(|own| format!("{}\t{}\n", own.word, own.said)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(word: &str) -> OwnWord {
        OwnWord::new(word, "win").unwrap()
    }

    fn found<'a>(word: &str, text: &'a str) -> Vec<&'a str> {
        own(word).places_in(text).into_iter().map(|place| &text[place]).collect()
    }

    #[test]
    fn a_word_is_found_where_it_stands_alone() {
        let text = "Nguyen, Nguyen\u{2019}s and Nguyen-Smith, not Nguyens or McNguyen. (Nguyen)";
        assert_eq!(found("Nguyen", text).len(), 4);
        assert_eq!(own("Nguyen").places_in("Mr. Nguyen's"), [4..10]);
        assert_eq!(found("al", "also Al\u{2019}s, d'al, al2"), ["Al"]);
        assert_eq!(found("Nguyen", "'Nguyen', \u{2018}Nguyen\u{2019}"), ["Nguyen", "Nguyen"]);
    }

    #[test]
    fn small_letters_are_every_way_to_write_it_and_a_capital_is_only_that_one() {
        assert_eq!(found("gif", "A gif, a GIF, a Gif."), ["gif", "GIF", "Gif"]);
        assert_eq!(found("Reading", "Reading and reading"), ["Reading"]);
        assert_eq!(found("Nguyen", "NGUYEN and nguyen"), ["NGUYEN"], "as in a heading");
        assert_eq!(found("US", "US, us and Us"), ["US"]);
        assert_eq!(found("LaTeX", "LaTeX, latex and LATEX"), ["LaTeX"]);
    }

    #[test]
    fn it_may_have_spaces_marks_and_digits_in_it() {
        assert_eq!(found("Saoirse Ronan", "Saoirse\nRonan and Saoirse"), ["Saoirse\nRonan"]);
        assert_eq!(found("O'Brien", "O\u{2019}Brien\u{2019}s"), ["O\u{2019}Brien"]);
        assert_eq!(found("C++", "In C++, C+ and C"), ["C++"]);
        assert_eq!(found("covid-19", "COVID-19 and Covid-191"), ["COVID-19"]);
        assert_eq!(found("Zoë", "Zoë and Zoe"), ["Zoë"]);
    }

    #[test]
    fn what_was_typed_is_tidied_or_refused() {
        let own = OwnWord::new("  Saoirse   Ronan ", " SUR-sha  ROH-nan ").unwrap();
        assert_eq!((own.word.as_str(), own.said.as_str()), ("Saoirse Ronan", "SUR-sha ROH-nan"));
        for word in ["", "  ", "-", "!?"] {
            assert_eq!(OwnWord::new(word, "win"), Err(NotAWord::NoWord), "{word:?}");
        }
        for said in ["", " ", "-", "123", "wˈɪn", "win!", "ウィン"] {
            assert_eq!(OwnWord::new("Nguyen", said), Err(NotAWord::NoSpelling), "{said:?}");
        }
        assert_eq!(OwnWord::new(&"a".repeat(61), "a"), Err(NotAWord::TooLong));
        assert_eq!(OwnWord::new("a", &"a".repeat(61)), Err(NotAWord::TooLong));
    }

    #[test]
    fn a_text_has_a_manner_only_by_the_words_that_are_in_it() {
        let words = OwnWords::default();
        assert_eq!(words.manner("Mr. Nguyen spoke."), "");
        let nguyen = OwnWord::new("Nguyen", "win").unwrap();
        let gif = OwnWord::new("gif", "jif").unwrap();
        words.set(vec![nguyen.clone(), gif.clone()]);
        let before = words.manner("Mr. Nguyen spoke.");
        assert!(!before.is_empty());
        assert_eq!(words.manner("Nobody spoke. Nguyens did."), "");

        words.set(vec![gif.clone(), nguyen]);
        assert_eq!(words.manner("Mr. Nguyen spoke."), before, "in whatever order they came");
        words.set(vec![OwnWord::new("Nguyen", "new-win").unwrap(), gif.clone()]);
        assert_ne!(words.manner("Mr. Nguyen spoke."), before);
        words.set(vec![gif]);
        assert_eq!(words.manner("Mr. Nguyen spoke."), "", "as if it had never been there");
    }

    #[test]
    fn the_longer_one_comes_first() {
        let words = OwnWords::default();
        words.set(vec![own("York"), own("New York")]);
        assert_eq!(words.list().iter().map(|own| own.word.clone()).collect::<Vec<_>>(), ["New York", "York"]);
    }
}
