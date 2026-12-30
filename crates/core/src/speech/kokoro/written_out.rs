//! A sentence for an engine that is handed text and not sounds: with its numbers, prices and short
//! forms in words, as they are said here, and with other letters for some words that are said two ways.
//!
//! The words of a number are not worked out a second time. The phonemizer has done that and gives the
//! sounds alone; as numbers are made of some eighty words, each of these is told by its sounds. So
//! "1849" is the same in every engine, and a year where it is one here.

use std::collections::HashMap;

use misaki_rs::{G2P, MToken};

use super::respelled::respelled;
use crate::speech::Accent;

/// Everything that a number, a price or a date can be made of, but for its plurals and ordinals.
const CARDINALS: &[&str] = &[
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "million",
    "billion",
    "trillion",
];
const OTHERS: &[&str] = &[
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
    "seventeenth",
    "eighteenth",
    "nineteenth",
    "twentieth",
    "thirtieth",
    "fortieth",
    "fiftieth",
    "sixtieth",
    "seventieth",
    "eightieth",
    "ninetieth",
    "hundredth",
    "thousandth",
    "millionth",
    "and",
    "point",
    "minus",
    "dollar",
    "dollars",
    "cent",
    "cents",
    "pound",
    "pounds",
    "pence",
    "euro",
    "euros",
    "the",
    "percent",
    "plus",
    "at",
];

/// What is written with a full stop or as a sign, and is one word when it is said.
const SHORT: &[(&str, &str)] = &[
    ("Mr", "Mister"),
    ("Mrs", "Missus"),
    ("Dr", "Doctor"),
    ("Prof", "Professor"),
    ("Jr", "Junior"),
    ("Sr", "Senior"),
    ("vs", "versus"),
    ("etc", "et cetera"),
    ("%", "percent"),
    ("&", "and"),
    ("+", "plus"),
    ("@", "at"),
];

pub(super) struct WrittenOut {
    accent: Accent,
    /// By their sounds without the marks of stress.
    by_sounds: HashMap<String, String>,
}

impl WrittenOut {
    pub(super) fn new(g2p: &G2P, accent: Accent) -> Self {
        let sounds = |word: &str| g2p.lexicon.get_word(word, "NN", None, None).map(|(sounds, _)| sounds);
        let mut by_sounds = HashMap::new();
        let mut put = |sounds: &str, word: String| {
            by_sounds.entry(plain(sounds)).or_insert(word);
        };
        for word in CARDINALS {
            let Some(sounds) = sounds(word) else { continue };
            put(&sounds, (*word).to_string());
            // "The 1980s".
            let many = match word.strip_suffix('y') {
                Some(stem) => format!("{stem}ies"),
                None if word.ends_with('x') => format!("{word}es"),
                None => format!("{word}s"),
            };
            put(&g2p.lexicon.append_s(&sounds), many);
        }
        for word in OTHERS {
            if let Some(sounds) = sounds(word) {
                put(&sounds, (*word).to_string());
            }
        }
        // The nought of 1905.
        if let Some(sounds) = sounds("O") {
            put(&sounds, "oh".to_string());
        }
        Self { accent, by_sounds }
    }

    /// The text of these tokens. `full` gives the tokens of what a short form stands for.
    pub(super) fn text(&self, tokens: &[MToken], full: &dyn Fn(&str) -> Option<Vec<MToken>>) -> String {
        let mut out = String::new();
        let mut was_changed = false;
        for token in tokens {
            let alias = token.underscore.as_ref().and_then(|more| more.alias.as_deref());
            let words = match alias {
                // "Louis XIV's" is "the 14th" with an s behind it.
                Some(alias) => {
                    let (whole, end) = alias.strip_suffix("'s").map_or((alias, ""), |whole| (whole, "'s"));
                    full(whole).map_or_else(|| whole.to_string(), |tokens| self.text(&tokens, &|_| None))
                        + end
                }
                None => self.of(token),
            };
            // "50%" and "£5" are two tokens each, without a space between them.
            let is_changed = words != token.text;
            let is_word = |sign: Option<char>| sign.is_some_and(char::is_alphanumeric);
            if (is_changed || was_changed)
                && is_word(out.chars().next_back())
                && is_word(words.chars().next())
            {
                out.push(' ');
            }
            was_changed = is_changed;
            out.push_str(words.trim());
            out.push_str(&token.whitespace);
        }
        out
    }

    fn of(&self, token: &MToken) -> String {
        let text = token.text.as_str();
        let is_money = token.underscore.as_ref().is_some_and(|more| more.currency.is_some());
        if is_money || text.contains(|sign: char| sign.is_ascii_digit()) {
            let words = token.phonemes.as_deref().and_then(|sounds| self.number(sounds));
            return words.unwrap_or_else(|| text.to_string());
        }
        // A sign before an amount, which is said after it.
        if matches!(text, "$" | "£" | "€") && token.phonemes.as_deref() == Some("") {
            return String::new();
        }
        let sounds = token.phonemes.as_deref().unwrap_or_default();
        if let Some(word) = respelled(text, sounds, self.accent) {
            return word;
        }
        let bare = text.strip_suffix('.').unwrap_or(text);
        SHORT
            .iter()
            .find(|(short, _)| *short == bare)
            .map_or_else(|| text.to_string(), |(_, full)| (*full).to_string())
    }

    /// `None` where any of it is not a number's.
    fn number(&self, sounds: &str) -> Option<String> {
        let word = |sounds: &str| self.by_sounds.get(&plain(sounds)).map(String::as_str);
        let words: Option<Vec<&str>> = sounds.split_whitespace().map(word).collect();
        words.filter(|words| !words.is_empty()).map(|words| words.join(" "))
    }
}

/// How a word is stressed, and how an American says a t between vowels, is another thing in a number.
fn plain(sounds: &str) -> String {
    sounds
        .chars()
        .filter(|sound| !matches!(sound, 'ˈ' | 'ˌ'))
        .map(|sound| if matches!(sound, 'T' | 'ɾ') { 't' } else { sound })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::respelled::names;
    use super::*;
    use crate::speech::OwnWord;
    use crate::speech::kokoro::phonemes::Phonemizer;

    /// Says for each text what is written. The dictionaries are read once: that takes long.
    fn check(accent: Accent, own: &[(&str, &str)], cases: &[(&str, &str)]) {
        let own: Vec<OwnWord> = own.iter().map(|(word, said)| OwnWord::new(word, said).unwrap()).collect();
        let phonemizer = Phonemizer::new(None, None).unwrap();
        for (text, words) in cases {
            assert_eq!(phonemizer.write(text, accent, &own).unwrap().text, *words);
        }
    }

    #[test]
    fn names_that_phonon_gets_wrong_are_in_letters_that_it_gets_right() {
        check(
            Accent::American,
            &[],
            &[
                ("Niamh met Enrique at Leigh's.", "Neev met Enreekay at Leigh's."),
                ("Isla's crepe, touché.", "Eyela's crepe, tooshay."),
                ("NIAMH was there.", "NIAMH was there."),
            ],
        );
        check(
            Accent::British,
            &[("Isla", "is-la")],
            &[("Leigh saw Isla in Derby.", "Lee saw isla in Dahbee.")],
        );
    }

    /// One that is not said there as the list has it would never be found: it would be of no use.
    #[test]
    fn every_name_in_the_list_is_said_in_a_sentence_as_the_list_has_it() {
        let phonemizer = Phonemizer::new(None, None).unwrap();
        for name in names() {
            let text = format!("We talked about {} for an hour.", name.word);
            let written = phonemizer.write(&text, name.accent, &[]).unwrap().text;
            assert_eq!(written, format!("We talked about {} for an hour.", name.written), "{}", name.word);
        }
    }

    #[test]
    fn numbers_dates_and_prices_are_in_words_as_kokoro_says_them() {
        for accent in [Accent::American, Accent::British] {
            check(
                accent,
                &[],
                &[
                    ("It was lit on 14 March 1849.", "It was lit on fourteen March eighteen forty nine."),
                    (
                        "In 1905 and 2001, not 1900.",
                        "In nineteen oh five and two thousand one, not nineteen hundred.",
                    ),
                    (
                        "The 1980s were 3.5 times as long.",
                        "The nineteen eighties were three point five times as long.",
                    ),
                    (
                        "They asked $12,500, or £1.50.",
                        "They asked twelve thousand five hundred dollars, or one pound and fifty pence.",
                    ),
                    ("It is worth $2 billion.", "It is worth two billion dollars."),
                    (
                        "The 23rd of 183 steps, 50% of it.",
                        "The twenty third of one hundred eighty three steps, fifty percent of it.",
                    ),
                    ("At -40 it freezes.", "At minus forty it freezes."),
                ],
            );
        }
    }

    #[test]
    fn what_is_written_short_is_in_full() {
        check(
            Accent::American,
            &[],
            &[
                ("Dr. Ellen Shaw met Mr. Hill.", "Doctor Ellen Shaw met Mister Hill."),
                ("Louis XIV died in St. Louis.", "Louis the fourteenth died in Saint Louis."),
                ("Chapter IX: 5 km to Mt. Hood.", "Chapter nine: five kilometers to Mount Hood."),
                ("A 5km run, and Louis XIV's hat.", "A five kilometers run, and Louis the fourteenth's hat."),
                ("He called Maj. Tom.", "He called Major Tom."),
            ],
        );
    }

    #[test]
    fn everything_else_is_as_it_stands() {
        let texts = [
            "\u{201c}Don\u{2019}t,\u{201d} she said \u{2014} \u{201c}it\u{2019}s the café\u{2019}s.\u{201d}",
            "The mother-in-law (his) can't, won't; or: \u{201c}No?\u{201d}",
            "A B-52 and an MP3 of R2-D2",
            "The wind will close the door, and they live there.",
        ];
        check(Accent::British, &[], &texts.map(|text| (text, text)));
        check(Accent::British, &[], &[("They came\n every  day.", "They came every day.")]);
    }

    #[test]
    fn a_word_that_is_said_two_ways_is_written_as_the_rules_say_it() {
        for accent in [Accent::American, Accent::British] {
            check(
                accent,
                &[],
                &[
                    ("They read every morning.", "They reed every morning."),
                    ("She read the letter and wept.", "She red the letter and wept."),
                    ("Have you read it yet?", "Have you red it yet?"),
                    ("Read the instructions.", "Reed the instructions."),
                    ("A lead pipe led to it.", "A led pipe led to it."),
                    ("He was reading in Reading.", "He was reading in Redding."),
                ],
            );
        }
        // What somebody has said themselves goes before that.
        check(Accent::British, &[("read", "rayd")], &[("They read.", "They rayd.")]);
    }

    #[test]
    fn a_persons_own_words_are_as_they_were_spelled() {
        let own = [("Nguyen", "win"), ("Saoirse", "SUR-sha")];
        let text = "Saoirse is Mr. Nguyen\u{2019}s, and Nguyen-Smith is not.";
        check(Accent::American, &own, &[(text, "sursha is Mister win\u{2019}s, and win Smith is not.")]);
    }

    #[test]
    fn every_word_of_the_sentence_is_there_with_its_sounds() {
        let text = "In 1849, Dr. Shaw paid £5 for 東京.";
        let written = Phonemizer::new(None, None).unwrap().write(text, Accent::American, &[]).unwrap();
        let words: Vec<&str> = written.words.iter().map(|(place, _)| &text[place.clone()]).collect();
        assert_eq!(words, ["In", "1849", "Dr.", "Shaw", "paid", "5", "for", "東京"]);
        assert!(written.words[..7].iter().all(|(_, sounds)| !sounds.is_empty()));
        assert_eq!(written.words[7].1, "", "nobody knows, and something is said all the same");
    }
}
