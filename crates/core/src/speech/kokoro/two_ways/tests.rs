//! How many of the words in `crates/core/tests/said_two_ways*.txt` are said right. To see which are
//! not, and the counts:
//!
//!     cargo test -p readaloud-core two_ways -- --nocapture
//!
//! And to read through what the rules make of a text, with READALOUD_TEXT naming a file:
//!
//!     cargo test -p readaloud-core two_ways -- --ignored --nocapture

use std::collections::HashMap;

use misaki_rs::MToken;
use sha2::{Digest, Sha256};

use crate::speech::Accent;
use crate::speech::kokoro::phonemes::Phonemizer;
use crate::speech::kokoro::short;
use crate::speech::kokoro::{Fallbacks, corrections};
use crate::text::Passage;

/// The sentences the rules were made with, and those that were only counted.
const SEEN: &str = include_str!("../../../../tests/said_two_ways.txt");
const UNSEEN: &str = include_str!("../../../../tests/said_two_ways_unseen.txt");

struct Case {
    word: String,
    /// The way that is right.
    way: String,
    sentence: String,
    /// Where the word is in it.
    at: usize,
}

fn phonemizer() -> Phonemizer {
    let fallbacks = Fallbacks::guessing().expect("the weights are in the crate");
    Phonemizer::new(fallbacks.american, fallbacks.british).expect("a phonemizer")
}

/// The ways to say each word: their names, and their sounds in both accents.
type Ways = HashMap<String, Vec<(String, [String; 2])>>;

fn read(set: &str, ways: &mut Ways) -> Vec<Case> {
    let mut cases = Vec::new();
    let mut word = String::new();
    for line in set.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        if let Some(head) = line.strip_prefix("= ") {
            let mut parts = head.split_whitespace();
            word = parts.next().expect("a word").to_string();
            let parts: Vec<&str> = parts.collect();
            for way in parts.chunks(3) {
                let [name, american, british] = way else { panic!("not a name and two ways: {line}") };
                let sounds = [plain(american), plain(british)];
                ways.entry(word.clone()).or_default().push((name.to_string(), sounds));
            }
            continue;
        }
        let (way, marked) = line.split_once(": ").expect("a name and a sentence");
        let at = marked.find('*').expect("a word between stars");
        assert!(ways[&word].iter().any(|(name, _)| name == way), "{word} has no way {way}");
        let (way, sentence) = (way.to_string(), marked.replace('*', ""));
        cases.push(Case { word: word.clone(), way, sentence, at });
    }
    cases
}

/// Without the marks of stress, which no two ways differ in alone.
fn plain(sounds: &str) -> String {
    sounds.replace(['ˈ', 'ˌ'], "")
}

/// The token that has the byte `at` in it.
fn token_at<'a>(sentence: &str, tokens: &'a [MToken], at: usize) -> Option<&'a MToken> {
    let mut cursor = 0;
    tokens.iter().find(|token| {
        let Some(found) = sentence[cursor..].find(token.text.as_str()) else { return false };
        cursor += found + token.text.len();
        cursor > at
    })
}

fn wrong(phonemizer: &Phonemizer, cases: &[Case], ways: &Ways, accent: Accent) -> Vec<String> {
    let of_accent = usize::from(accent == Accent::British);
    let mut wrong = Vec::new();
    for case in cases {
        let tokens = phonemizer.tokens(&case.sentence, accent).expect("English");
        let token = token_at(&case.sentence, &tokens, case.at).expect("the word is there");
        let said = plain(token.phonemes.as_deref().unwrap_or_default());
        let ways = &ways[&case.word];
        let right = &ways.iter().find(|(name, _)| *name == case.way).expect("it was looked for").1[of_accent];
        if !said.contains(right.as_str()) {
            wrong.push(format!("{} [{}] {said}, not {right}: {}", token.text, token.tag, case.sentence));
        }
    }
    wrong
}

/// How many may be wrong in each accent. Fewer is welcome: then the number here goes down.
const WRONG: [(&str, &str, usize); 2] = [("seen", SEEN, 0), ("unseen", UNSEEN, 1)];

#[test]
fn words_that_are_said_two_ways_are_said_the_right_one() {
    let phonemizer = phonemizer();
    let mut ways = Ways::new();
    for (name, set, allowed) in WRONG {
        let cases = read(set, &mut ways);
        for accent in [Accent::American, Accent::British] {
            let wrong = wrong(&phonemizer, &cases, &ways, accent);
            println!("{name}, {accent:?}: {} right of {}", cases.len() - wrong.len(), cases.len());
            wrong.iter().for_each(|line| println!("    {line}"));
            assert!(wrong.len() <= allowed, "{name}, {accent:?}: {} wrong", wrong.len());
        }
    }
}

/// How all of these sentences are said, and the words in the list of corrections, in one number.
const DIGEST: &str = "a20cdaf2414d15f4";

#[test]
fn another_way_to_say_a_sentence_has_another_number() {
    let phonemizer = phonemizer();
    let mut ways = Ways::new();
    let mut hash = Sha256::new();
    let cases = WRONG.into_iter().flat_map(|(_, set, _)| read(set, &mut ways)).map(|case| case.sentence);
    let cases = cases.chain(short::tests::PAIRS.iter().map(|(short, _)| short.to_string()));
    for line in corrections::LIST.lines().filter(|line| !line.starts_with('#')) {
        hash.update(line);
    }
    for sentence in cases {
        for accent in [Accent::American, Accent::British] {
            for token in phonemizer.tokens(&sentence, accent).expect("English") {
                hash.update(token.phonemes.unwrap_or_default());
                hash.update(" ");
            }
        }
    }
    let digest = format!("{:x}", hash.finalize());
    assert_eq!(
        &digest[..16],
        DIGEST,
        "sentences are said otherwise than before. Speech that was kept and files that were saved must \
         not be taken for what is said now: give READING in kokoro/mod.rs the next number, unless the \
         last release has a lower one already, and put this digest here"
    );
}

/// Every place in a text where one of the words stands, how it is said there, and whether that is
/// the doing of the rules or of the dictionary alone.
#[test]
#[ignore = "prints what somebody has to read through"]
fn what_the_rules_make_of_a_text() {
    let file = std::env::var("READALOUD_TEXT").expect("READALOUD_TEXT names a text file");
    let text = std::fs::read_to_string(file).expect("a text");
    let phonemizer = Phonemizer::new(None, None).expect("a phonemizer");
    let mut ways = Ways::new();
    read(SEEN, &mut ways);
    let is_one = |word: &str| ways.keys().any(|known| known.eq_ignore_ascii_case(word));
    let passage = Passage::from_plain_text(text, "en");
    for sentence in passage.sentences() {
        let sentence = passage.sentence_text(sentence).split_whitespace().collect::<Vec<_>>().join(" ");
        if !sentence.split(|letter: char| !letter.is_alphanumeric()).any(is_one) {
            continue;
        }
        let before = phonemizer.by_the_dictionary(&sentence, Accent::American).expect("English");
        let mut after = before.clone();
        super::settle(&mut after, Accent::American);
        for (before, after) in before.iter().zip(&after).filter(|(_, after)| is_one(&after.text)) {
            let who = if before.phonemes == after.phonemes { "dictionary" } else { "rule" };
            let said = after.phonemes.as_deref().unwrap_or("-");
            println!("{who}\t{} [{}] {said}\t{sentence}", after.text, after.tag);
        }
    }
}
