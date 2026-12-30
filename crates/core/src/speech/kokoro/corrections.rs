//! Words the dictionaries get wrong, or do not have and are guessed badly: `corrections.txt`.

use misaki_rs::Lexicon;
use misaki_rs::lexicon::PhonemeEntry;

use crate::speech::Accent;

pub(super) const LIST: &str = include_str!("corrections.txt");

/// Puts the list into a dictionary, before what it has. Whatever is made from a word is right with
/// it then: "Nicole's".
pub(super) fn correct(lexicon: &mut Lexicon, accent: Accent) {
    for (word, american, british) in entries() {
        // A word with a capital answers for the one without where that is not known. One that only
        // the second dictionary knows would not be found any more.
        let small = word.to_lowercase();
        if small != word
            && !lexicon.golds.contains_key(&small)
            && let Some(entry) = lexicon.silvers.get(&small).cloned()
        {
            lexicon.golds.insert(small, entry);
        }
        let sounds = if accent == Accent::American { american } else { british };
        lexicon.golds.insert(word.to_string(), PhonemeEntry::Simple(sounds.to_string()));
    }
}

/// A word, and its sounds in the American and in the British accent.
fn entries() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    LIST.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| {
        let mut parts = line.split('\t');
        Some((parts.next()?, parts.next()?, parts.next()?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::kokoro::Fallbacks;
    use crate::speech::kokoro::phonemes::Phonemizer;

    fn phonemizer() -> Phonemizer {
        let fallbacks = Fallbacks::guessing().expect("the weights are in the crate");
        Phonemizer::new(fallbacks.american, fallbacks.british).expect("a phonemizer")
    }

    fn say(phonemizer: &Phonemizer, text: &str, accent: Accent) -> String {
        let spoken = phonemizer.phonemize(text, accent, &[]).expect("a word");
        phonemizer.written(&spoken.tokens)
    }

    #[test]
    fn every_line_is_a_word_and_its_sounds_in_both_accents_once() {
        let lines = LIST.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).count();
        let mut words: Vec<&str> = entries().map(|(word, ..)| word).collect();
        assert_eq!(words.len(), lines);
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), lines, "a word stands there twice");
    }

    #[test]
    fn every_word_is_said_as_the_list_has_it() {
        let phonemizer = phonemizer();
        for (word, american, british) in entries() {
            for (accent, sounds) in [(Accent::American, american), (Accent::British, british)] {
                assert_eq!(say(&phonemizer, word, accent), sounds.replace('ɾ', "T"), "{word}");
            }
        }
    }

    #[test]
    fn a_word_that_is_in_the_list_would_be_said_otherwise_without_it() {
        let fallbacks = Fallbacks::guessing().expect("the weights are in the crate");
        let phonemizer =
            Phonemizer::from_dictionaries(fallbacks.american, fallbacks.british).expect("a phonemizer");
        let is_needed = |(word, american, british): &(&str, &str, &str)| {
            say(&phonemizer, word, Accent::American) != american.replace('ɾ', "T")
                || say(&phonemizer, word, Accent::British) != *british
        };
        let idle: Vec<_> = entries().filter(|entry| !is_needed(entry)).collect();
        assert!(idle.is_empty(), "{idle:?}");
    }

    #[test]
    fn what_is_made_from_a_word_is_right_with_it() {
        let phonemizer = phonemizer();
        let american = |text: &str| say(&phonemizer, text, Accent::American);
        assert_eq!(american("Nicole's"), "nɪkˈOlz");
        assert_eq!(american("SEAN"), "ʃˈɔn");
        assert_eq!(american("Zoë"), "zˈOi");
        assert_eq!(american("clichés"), "kliʃˈAz");
        assert_eq!(american("résumés"), "ɹˈɛzəmˌAz");
        assert_eq!(american("José"), "hOzˈA");
        // And a word with a small letter stays what it was.
        assert_eq!(american("Ravel"), "ɹəvˈɛl");
        assert_eq!(american("ravel"), "ɹˈævᵊl");
        assert_eq!(american("expose"), "ɪkspˈOz");
    }
}
