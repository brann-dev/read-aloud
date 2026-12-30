//! Words that are written one way and said two ways: "I read it now" and "I read it then", a bow
//! of ribbon and the bow of a ship.
//!
//! The phonemizer finds the kind of every word (noun, verb and so on) and the dictionary has a way
//! to say it for each. That settles most of them, "a live show" and "they live here", and leaves
//! two sorts. Where both ways are of the same kind, somebody has to look at what stands around the
//! word; and some words are reliably taken for the wrong kind. Both are done here, by rules for
//! each word, after the phonemizer and before the sounds are put together.
//!
//! A rule that finds nothing to go by leaves the word as the dictionary has it, or says it the way
//! it is most often said in what people have read to them: books and articles. Which way that is
//! stands at each rule. How often they are right: docs/results/pronunciation.md.

mod nouns;
mod seen;
mod tense;
#[cfg(test)]
mod tests;

use misaki_rs::MToken;

use self::seen::{Look, Sentence};
use crate::speech::Accent;

/// A way to say a word: the sounds in the American and in the British accent.
pub(super) type Way = (&'static str, &'static str);

/// Gives the words that are said two ways the sounds they have in this sentence.
pub(super) fn settle(tokens: &mut [MToken], accent: Accent) {
    let sentence = Sentence::new(tokens);
    for (at, token) in tokens.iter_mut().enumerate() {
        if let Some((american, british)) = Look::new(&sentence, at).as_ref().and_then(way) {
            let sounds = if accent == Accent::American { american } else { british };
            token.phonemes = Some(sounds.to_string());
        }
    }
}

/// How the word is said there. `None` for most words, and where the dictionary may decide.
fn way(look: &Look<'_>) -> Option<Way> {
    match look.word() {
        "read" => tense::read(look),
        "used" => nouns::used(look),
        "lead" => nouns::lead(look),
        "bow" => nouns::bow(look),
        "bows" => nouns::bows(look),
        "bass" | "basses" => nouns::bass(look),
        "tear" | "tears" => nouns::tear(look),
        "wound" => nouns::wound(look),
        "wind" | "winds" => nouns::wind(look),
        "live" => nouns::live(look),
        "close" => nouns::close(look),
        "row" | "rows" => nouns::row(look),
        "minute" => nouns::minute(look),
        "content" => nouns::content(look),
        "contract" => nouns::contract(look),
        "desert" => nouns::desert(look),
        "deserts" => nouns::deserts(look),
        "separate" => nouns::separate(look),
        "deliberate" => nouns::deliberate(look),
        "graduate" => nouns::graduate(look),
        "invalid" => nouns::invalid(look),
        "bases" => nouns::bases(look),
        "axes" => nouns::axes(look),
        "resume" | "resumes" => nouns::resume(look),
        "polish" => nouns::polish(look),
        "reading" => nouns::reading(look),
        "nice" => nouns::nice(look),
        "job" => nouns::job(look),
        "mobile" => nouns::mobile(look),
        "aged" => nouns::aged(look),
        "beloved" => nouns::beloved(look),
        "blessed" => nouns::blessed(look),
        "cursed" => Some(nouns::CURSED),
        "learned" => nouns::learned(look),
        _ => None,
    }
}

/// "The" and "to" sound otherwise before a vowel. To be called for the word before one that was
/// given other sounds than the dictionary has.
pub(super) fn before(token: &mut MToken, sounds: &str) {
    const VOWELS: &str = "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ";
    let is_vowel =
        sounds.chars().find(|sound| !matches!(sound, 'ˈ' | 'ˌ')).is_some_and(|sound| VOWELS.contains(sound));
    let sounds = match (token.text.to_lowercase().as_str(), is_vowel) {
        ("the", true) => "ði",
        ("the", false) => "ðə",
        ("to", true) => "tʊ",
        ("to", false) => "tə",
        _ => return,
    };
    token.phonemes = Some(sounds.to_string());
}
