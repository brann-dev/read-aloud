//! How somebody writes down for another how a name is said: "nih-KOHL", "win", "SUR-sha".
//!
//! There is no rule for that, only habits, and they are these: words that everybody knows ("win",
//! "coal"); hyphens between the parts of a word; the loud part in capitals; and letters that can
//! be read in one way only, "ee", "oh", "ah". What none of these explains is guessed, as any
//! unknown word is.

use misaki_rs::Lexicon;

use crate::speech::Accent;

const VOWELS: &str = "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ";

/// The same for an engine that is handed text and reads that by its own lights: "SUR-sha" as "sursha".
/// Capitals would be taken for letters that are said one by one, and most hyphens for the beginning of
/// another word. Between two vowels one is needed: "ahnahees" is said in another way than "ah-nah-EES".
/// Of 24 such spellings most were said best like this (docs/results/pronunciation.md).
pub(crate) fn plainly(said: &str) -> String {
    let small = said.to_lowercase();
    let mut out = String::with_capacity(small.len());
    for part in small.split('-').filter(|part| !part.is_empty()) {
        let is_vowel = |sign: Option<char>| sign.is_some_and(|sign| "aeiouy".contains(sign));
        // "ah", "ow", "my": what ends the vowel would begin the next part.
        let ends_open = out.ends_with('y') || out.ends_with(['h', 'w']) && is_vowel(out.chars().rev().nth(1));
        if ends_open && is_vowel(part.chars().next()) {
            out.push('-');
        }
        out.push_str(part);
    }
    out
}

/// The sounds of what somebody typed. `guess` is asked for a part that is no word and has letters
/// that can be read in more ways than one. `None` when there is nothing in it that can be said.
pub(super) fn sounds(
    said: &str,
    accent: Accent,
    lexicon: &Lexicon,
    guess: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let speller = Speller { accent, lexicon, guess };
    let words: Vec<String> = said.split_whitespace().filter_map(|word| speller.word(word)).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

struct Speller<'a> {
    accent: Accent,
    lexicon: &'a Lexicon,
    guess: &'a dyn Fn(&str) -> Option<String>,
}

impl Speller<'_> {
    fn word(&self, word: &str) -> Option<String> {
        let letters =
            |part: &str| part.chars().filter(|sign| sign.is_alphabetic() || *sign == '\'').collect();
        let parts: Vec<String> =
            word.split('-').map(letters).filter(|part: &String| !part.is_empty()).collect();
        if let [only] = parts.as_slice() {
            return self.whole(&only.to_lowercase());
        }
        let is_loud = |part: &String| part.chars().all(char::is_uppercase);
        // Where nobody says which is loud, it is the first, as in most English words.
        let some_are = parts.iter().any(is_loud) && !parts.iter().all(is_loud);
        let mut out = String::new();
        for (at, part) in parts.iter().enumerate() {
            let loud = if some_are { is_loud(part) } else { at == 0 };
            out.push_str(&self.part(&part.to_lowercase(), loud)?);
        }
        (!out.is_empty()).then_some(out)
    }

    /// A word without a hyphen in it.
    fn whole(&self, word: &str) -> Option<String> {
        let sounds = self
            .known(word)
            .or_else(|| self.by_its_letters(word, true, Letters::Plain))
            .or_else(|| (self.guess)(word))
            .or_else(|| self.by_its_letters(word, true, Letters::Any))?;
        let is_loud = sounds.contains('ˈ');
        Some(if is_loud { sounds } else { stressed(&sounds.replace('ˌ', "")) })
    }

    /// One part of a word that is written with hyphens.
    fn part(&self, part: &str, loud: bool) -> Option<String> {
        let sounds = self
            .is_written_out(part)
            .then(|| self.by_its_letters(part, loud, Letters::Plain))
            .flatten()
            .or_else(|| self.known(part))
            .or_else(|| self.by_its_letters(part, loud, Letters::Any))
            .or_else(|| (self.guess)(part))?;
        let quiet = sounds.replace(['ˈ', 'ˌ'], "");
        Some(if loud { stressed(&quiet) } else { quiet })
    }

    /// Whether nobody writes it so but to say how it is said: "huh", "kohl", "ay".
    fn is_written_out(&self, part: &str) -> bool {
        ["ah", "eh", "ih", "oh", "uh"].iter().any(|vowel| part.contains(vowel))
            || CLEAR_VOWELS.iter().any(|(written, ..)| *written == part)
    }

    fn known(&self, word: &str) -> Option<String> {
        // Two letters are a word ("me") or none; the dictionaries have many as abbreviations.
        let is_word = self.lexicon.in_gold(word) || (word.len() > 3 && self.lexicon.is_known(word, "NN"));
        let (sounds, _) = is_word.then(|| self.lexicon.get_word(word, "NN", None, None)).flatten()?;
        (!sounds.is_empty()).then(|| sounds.replace('ɾ', "T").replace('ʔ', "t"))
    }

    /// Letter by letter, as far as [`Letters`] lets it.
    fn by_its_letters(&self, word: &str, loud: bool, letters: Letters) -> Option<String> {
        let british = self.accent == Accent::British;
        let mut out = String::new();
        let mut rest = word;
        let mut has_vowel = false;
        while !rest.is_empty() {
            let is_start = rest.len() == word.len();
            // "y" is a consonant before a vowel: "yah".
            let is_y = rest.starts_with('y') && rest[1..].starts_with(['a', 'e', 'i', 'o', 'u']);
            let vowel = CLEAR_VOWELS.iter().find(|(written, ..)| !is_y && rest.starts_with(written));
            if let Some((written, american, in_britain)) = vowel {
                // "uh" and "er" are other sounds in a loud part than in a quiet one.
                let is_strong = loud && !has_vowel;
                let sounds = if british { in_britain } else { american };
                out.push_str(match (*written, is_strong) {
                    ("uh", true) => "ʌ",
                    ("er" | "ur" | "ir", true) if british => "ɜː",
                    ("er" | "ur" | "ir", true) => "ɜɹ",
                    _ => sounds,
                });
                has_vowel = true;
                rest = &rest[written.len()..];
                continue;
            }
            if let Some((written, sounds)) = CONSONANTS.iter().find(|(written, _)| rest.starts_with(written))
                && (*written != "y" || is_y)
            {
                // Written twice, said once: "nikk".
                let twice = written.len() == 1 && rest[1..].starts_with(written);
                out.push_str(sounds);
                rest = &rest[written.len() + usize::from(twice)..];
                continue;
            }
            if letters != Letters::Any {
                return None;
            }
            let (letter, after) = rest.split_at(1);
            let is_end = after.is_empty();
            // "mike", "kate": the last letter says how the other one is said.
            let before_silent_e =
                after.len() == 2 && after.ends_with('e') && !after.starts_with(['a', 'e', 'i', 'o', 'u']);
            let is_open = is_end || before_silent_e;
            if letter == "e" && is_end && has_vowel && !is_start {
                break;
            }
            out.push_str(match (letter, is_open) {
                ("a", _) if before_silent_e => "A",
                ("a", true) if !loud => "ə",
                ("a", true) if british => "ɑː",
                ("a", true) => "ɑ",
                ("a", false) if british => "a",
                ("a", false) => "æ",
                ("e", true) if british => "iː",
                ("e", true) => "i",
                ("e", false) => "ɛ",
                ("i" | "y", _) if before_silent_e => "I",
                ("i", true) if loud && british => "iː",
                ("i", true) if loud => "i",
                ("y", true) if loud => "I",
                ("y", true) => "i",
                ("i" | "y", _) => "ɪ",
                ("o", true) if british => "Q",
                ("o", true) => "O",
                ("o", false) if british => "ɒ",
                ("o", false) => "ɑ",
                ("u", true) if british => "uː",
                ("u", true) => "u",
                ("u", false) => "ʌ",
                _ => return None,
            });
            has_vowel = true;
            rest = after;
        }
        has_vowel.then_some(out)
    }
}

/// How sure the letters have to be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Letters {
    /// Every vowel is one that can be read in one way.
    Plain,
    Any,
}

/// With the mark of the loud part, which stands right before its first vowel.
fn stressed(sounds: &str) -> String {
    match sounds.find(|sound| VOWELS.contains(sound)) {
        Some(at) => format!("{}ˈ{}", &sounds[..at], &sounds[at..]),
        None => sounds.to_string(),
    }
}

/// Vowels as they are written for somebody who is to say them, in the American and in the British
/// accent. The longer ones come first.
const CLEAR_VOWELS: &[(&str, &str, &str)] = &[
    ("eye", "I", "I"),
    ("igh", "I", "I"),
    ("ayr", "ɛɹ", "ɛː"),
    ("air", "ɛɹ", "ɛː"),
    ("eer", "ɪɹ", "ɪə"),
    ("oor", "ʊɹ", "ɔː"),
    ("ore", "ɔɹ", "ɔː"),
    ("ahr", "ɑɹ", "ɑː"),
    ("ar", "ɑɹ", "ɑː"),
    ("or", "ɔɹ", "ɔː"),
    ("er", "əɹ", "ə"),
    ("ur", "əɹ", "ə"),
    ("ir", "əɹ", "ə"),
    ("ay", "A", "A"),
    ("ai", "A", "A"),
    ("ee", "i", "iː"),
    ("oo", "u", "uː"),
    ("oh", "O", "Q"),
    ("oa", "O", "Q"),
    ("ow", "W", "W"),
    ("oy", "Y", "Y"),
    ("oi", "Y", "Y"),
    ("aw", "ɔ", "ɔː"),
    ("ah", "ɑ", "ɑː"),
    ("eh", "ɛ", "ɛ"),
    ("ih", "ɪ", "ɪ"),
    ("uh", "ə", "ə"),
];

const CONSONANTS: &[(&str, &str)] = &[
    ("tch", "ʧ"),
    ("ch", "ʧ"),
    ("sh", "ʃ"),
    ("zh", "ʒ"),
    ("th", "θ"),
    ("dh", "ð"),
    ("ph", "f"),
    ("kh", "k"),
    ("gh", "ɡ"),
    ("wh", "w"),
    ("ck", "k"),
    ("qu", "kw"),
    ("ng", "ŋ"),
    ("nk", "ŋk"),
    ("b", "b"),
    ("c", "k"),
    ("d", "d"),
    ("f", "f"),
    ("g", "ɡ"),
    ("h", "h"),
    ("j", "ʤ"),
    ("k", "k"),
    ("l", "l"),
    ("m", "m"),
    ("n", "n"),
    ("p", "p"),
    ("q", "k"),
    ("r", "ɹ"),
    ("s", "s"),
    ("t", "t"),
    ("v", "v"),
    ("w", "w"),
    ("x", "ks"),
    ("y", "j"),
    ("z", "z"),
    ("'", ""),
];

#[cfg(test)]
mod tests {
    use misaki_rs::Language;

    use super::*;

    /// Nothing is guessed here: a "?" in its place.
    fn say(said: &str) -> [String; 2] {
        thread_local! {
            static LEXICONS: [Lexicon; 2] = [Lexicon::new(Language::EnglishUS), Lexicon::new(Language::EnglishGB)];
        }
        let guess = |_: &str| Some("?".to_string());
        LEXICONS.with(|[american, british]| {
            [(Accent::American, american), (Accent::British, british)]
                .map(|(accent, lexicon)| sounds(said, accent, lexicon, &guess).unwrap_or_default())
        })
    }

    #[test]
    fn for_an_engine_that_reads_it_is_written_as_one_word() {
        for (said, written) in [
            ("win", "win"),
            ("SUR-sha", "sursha"),
            ("nih-KOHL", "nihkohl"),
            ("ess cue ell", "ess cue ell"),
            ("ah-nah-EES", "ahnah-ees"),
            ("her-MY-oh-nee", "hermy-ohnee"),
            ("ee-an", "eean"),
            ("-", ""),
        ] {
            assert_eq!(plainly(said), written);
        }
    }

    #[test]
    fn a_word_that_everybody_knows_is_said_as_that_word() {
        assert_eq!(say("win"), ["wˈɪn", "wˈɪn"]);
        assert_eq!(say("WIN"), say("win"), "capitals alone say nothing");
        assert_eq!(say("knee coal"), ["nˈi kˈOl", "nˈiː kˈQl"]);
        assert_eq!(say("sequel"), ["sˈikwəl", "sˈiːkwᵊl"]);
    }

    #[test]
    fn parts_with_hyphens_are_one_word_with_the_loud_one_in_capitals() {
        assert_eq!(say("nih-KOHL"), ["nɪkˈOl", "nɪkˈQl"]);
        assert_eq!(say("shi-VAWN"), ["ʃɪvˈɔn", "ʃɪvˈɔːn"]);
        assert_eq!(say("SUR-sha"), ["sˈɜɹʃə", "sˈɜːʃə"]);
        assert_eq!(say("her-MY-uh-nee"), ["hɜɹmˈIəni", "hɜːmˈIəniː"]);
        assert_eq!(say("wuh-JEE-huh"), ["wəʤˈihə", "wəʤˈiːhə"]);
        assert_eq!(say("ay-oh-DEH-jee"), ["AOdˈɛʤi", "AQdˈɛʤiː"]);
    }

    #[test]
    fn without_capitals_the_first_part_is_the_loud_one() {
        assert_eq!(say("keer-uh"), ["kˈɪɹə", "kˈɪəə"]);
        assert_eq!(say("day-tuh"), ["dˈAtə", "dˈAtə"]);
        assert_eq!(say("DAY-TUH"), say("day-tuh"));
    }

    #[test]
    fn letters_that_can_be_read_in_one_way_need_no_dictionary() {
        assert_eq!(say("neekohl")[0], "nˈikOl");
        assert_eq!(say("zheel")[0], "ʒˈil");
        assert_eq!(say("drayk")[0], "dɹˈAk");
        assert_eq!(say("yohk-chah")[0], "jˈOkʧɑ");
        assert_eq!(say("kee-ahn")[0], "kˈiɑn");
    }

    #[test]
    fn what_can_be_read_in_two_ways_is_guessed() {
        assert_eq!(say("shivawn")[0], "?");
    }

    #[test]
    fn nothing_to_say() {
        for said in ["", " - ", "123", "!?"] {
            assert_eq!(say(said), ["", ""], "{said:?}");
        }
    }

    #[test]
    fn every_sound_is_one_that_kokoro_has() {
        let table: std::collections::HashMap<String, i64> =
            serde_json::from_str(include_str!("vocab.json")).unwrap();
        let written = CLEAR_VOWELS.iter().flat_map(|(_, american, british)| [american, british]);
        for sound in
            written.chain(CONSONANTS.iter().map(|(_, sounds)| sounds)).flat_map(|sounds| sounds.chars())
        {
            assert!(table.contains_key(&sound.to_string()), "{sound}");
        }
    }
}
