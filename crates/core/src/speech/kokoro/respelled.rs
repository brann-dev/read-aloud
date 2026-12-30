//! Words that are said two ways, for an engine that is handed text: "She red the letter".
//!
//! Which way a word is said in a sentence, the rules know (`two_ways`). Phonon goes by its own lights
//! and is wrong about one in three of them. It cannot be told the sounds, but it can be given another
//! word that is said so, or letters that it reads so. Those here were tried on every sentence there is
//! for the word, in two voices, and are said right clearly more often than the word as it is written
//! (docs/results/pronunciation.md). A word that is not here is best left as it stands, or nothing that
//! was tried was better.

use crate::speech::Accent;

/// A word, how it is said in the American and in the British accent, and what to write for that. A
/// capital counts: Reading is a town.
const LIST: &[(&str, &str, &str, &str)] = &[
    ("read", "ɹˈid", "ɹˈiːd", "reed"),
    ("read", "ɹˈɛd", "ɹˈɛd", "red"),
    ("well-read", "wˌɛlɹˈɛd", "wˌɛlɹˈɛd", "well-red"),
    ("lead", "lˈɛd", "lˈɛd", "led"),
    ("bass", "bˈæs", "bˈas", "basse"),
    ("wound", "wˈWnd", "wˈWnd", "wownd"),
    ("tear", "tˈɪɹ", "tˈɪə", "teer"),
    ("tears", "tˈɛɹz", "tˈɛːz", "tares"),
    ("wind", "wˈInd", "wˈInd", "whined"),
    ("row", "ɹˈW", "ɹˈW", "raow"),
    ("row", "ɹˈO", "ɹˈQ", "roe"),
    ("sow", "sˈW", "sˈW", "saow"),
    ("dove", "dˈOv", "dˈQv", "doav"),
    ("minute", "mInˈut", "mInjˈuːt", "mynewt"),
    ("content", "kəntˈɛnt", "kəntˈɛnt", "kuntent"),
    ("contract", "kəntɹˈækt", "kəntɹˈakt", "kuntract"),
    ("desert", "dəzˈɜɹt", "dɪzˈɜːt", "dessert"),
    ("object", "əbʤˈɛkt", "əbʤˈɛkt", "ubject"),
    ("record", "ɹəkˈɔɹd", "ɹɪkˈɔːd", "rikord"),
    ("present", "pɹizˈɛnt", "pɹɪzˈɛnt", "pre-zent"),
    ("perfect", "pəɹfˈɛkt", "pəfˈɛkt", "perfekt"),
    ("refuse", "ɹˈɛfjˌus", "ɹˈɛfjuːs", "ref-use"),
    ("rebel", "ɹəbˈɛl", "ɹɪbˈɛl", "re-bell"),
    ("suspect", "səspˈɛkt", "səspˈɛkt", "suspekt"),
    ("invalid", "ˈɪnvəlɪd", "ˈɪnvəlɪd", "invuhlid"),
    ("bases", "bˈAsiz", "bˈAsiːz", "bayseez"),
    ("axes", "ˈæksˌiz", "ˈaksiːz", "akseez"),
    ("aged", "ˈAʤɪd", "ˈAʤɪd", "ayjid"),
    ("learned", "lˈɜɹnɪd", "lˈɜːnɪd", "lurnid"),
    ("Reading", "ɹˈɛdɪŋ", "ɹˈɛdɪŋ", "Redding"),
    ("Nice", "nˈis", "nˈiːs", "Neess"),
    ("Job", "ʤˈOb", "ʤˈQb", "Jobe"),
    ("Mobile", "mObˈil", "mQbˈiːl", "Mobeel"),
];

/// Names and words that no dictionary has, in the same way: a word, its accent, its sounds, what to write.
const NAMES: &str = include_str!("respelled.txt");

/// What to write for a word that is said so. `None` where it stays as it is.
pub(super) fn respelled(word: &str, sounds: &str, accent: Accent) -> Option<String> {
    if let Some(owner) = word.strip_suffix("'s").or_else(|| word.strip_suffix('s')?.strip_suffix('\u{2019}'))
    {
        let without = ["ᵻz", "ɪz", "z", "s"].iter().filter_map(|end| sounds.strip_suffix(end));
        let owner = without.filter_map(|sounds| respelled(owner, sounds, accent)).next()?;
        return Some(format!("{owner}'s"));
    }
    let small = word.to_lowercase();
    let is_it = |known: &str, said: &str| said == sounds && (known == word || known == small);
    let two_ways = LIST.iter().find_map(|(known, american, british, written)| {
        let said = if accent == Accent::American { american } else { british };
        is_it(known, said).then_some(*written)
    });
    let written = two_ways.or_else(|| {
        names().find(|name| name.accent == accent && is_it(name.word, name.sounds)).map(|name| name.written)
    })?;
    let has_capital = word.starts_with(char::is_uppercase);
    let mut letters = written.chars();
    let first = letters.next().map(|first| if has_capital { first.to_ascii_uppercase() } else { first });
    Some(first.into_iter().chain(letters).collect())
}

pub(super) struct Name {
    pub(super) word: &'static str,
    pub(super) accent: Accent,
    pub(super) sounds: &'static str,
    pub(super) written: &'static str,
}

pub(super) fn names() -> impl Iterator<Item = Name> {
    NAMES.lines().filter(|line| !line.starts_with('#')).filter_map(|line| {
        let mut parts = line.split('\t');
        let (word, accent) = (parts.next()?, parts.next()?);
        let accent = if accent == "en-us" { Accent::American } else { Accent::British };
        Some(Name { word, accent, sounds: parts.next()?, written: parts.next()? })
    })
}
