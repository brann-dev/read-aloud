//! Words the dictionaries do not have: names, mostly. A small network guesses how they
//! are said from their spelling (`readaloud-g2p-fallback`).

use misaki_rs::Fallback;
use misaki_rs::fallback::FallbackError;
use readaloud_g2p_fallback::NeuralG2p;

use super::Fallbacks;
use crate::speech::SpeechError;

struct Guess {
    network: NeuralG2p,
}

impl Fallbacks {
    /// A guess for every unknown word, in both accents.
    pub fn guessing() -> Result<Self, SpeechError> {
        let load = |accent| {
            let network = NeuralG2p::new(accent)
                .map_err(|error| SpeechError::Phonemes(format!("the guesser for unknown words: {error}")))?;
            Ok::<Option<Box<dyn Fallback>>, SpeechError>(Some(Box::new(Guess { network })))
        };
        Ok(Self {
            american: load(readaloud_g2p_fallback::Accent::American)?,
            british: load(readaloud_g2p_fallback::Accent::British)?,
        })
    }
}

impl Fallback for Guess {
    fn phonemize(&self, word: &str) -> Result<String, FallbackError> {
        // `NoPhonemes` leaves this one word out; any other error would stop the sentence.
        let nothing = || FallbackError::NoPhonemes { word: word.to_string() };
        if !can_guess(word) {
            return Err(nothing());
        }
        match self.network.phonemize(word) {
            Ok(sounds) if !sounds.is_empty() => Ok(sounds),
            _ => Err(nothing()),
        }
    }
}

/// The network was taught the 26 letters, the apostrophe, the hyphen and the full stop.
/// To anything else it gives an answer that means nothing: "東京" came out as "ex".
fn can_guess(word: &str) -> bool {
    word.chars().any(|letter| letter.is_ascii_alphabetic())
        && word.chars().all(|letter| letter.is_ascii_alphabetic() || matches!(letter, '\'' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::Accent;
    use crate::speech::kokoro::phonemes::Phonemizer;

    #[test]
    fn only_words_of_letters_are_guessed() {
        assert!(can_guess("Okafor"));
        assert!(can_guess("O'Malley-Okafor"));
        assert!(!can_guess("東京"));
        assert!(!can_guess("café"));
        assert!(!can_guess("x86"));
        assert!(!can_guess("--"));
    }

    #[test]
    fn a_name_no_dictionary_has_is_spoken_and_not_skipped() {
        let fallbacks = Fallbacks::guessing().expect("the weights are in the crate");
        let phonemizer = Phonemizer::new(fallbacks.american, fallbacks.british).expect("a phonemizer");
        let text = "Dr. Okafor met Zyxwana.";
        for accent in [Accent::American, Accent::British] {
            let spoken = phonemizer.phonemize(text, accent, &[]).expect("phonemes");
            assert!(spoken.skipped.is_empty(), "skipped {:?}", spoken.skipped);
            let words: Vec<&str> = spoken.words.iter().map(|word| &text[word.text.clone()]).collect();
            assert!(words.contains(&"Okafor") && words.contains(&"Zyxwana"), "{words:?}");
        }
    }

    #[test]
    fn a_word_it_cannot_guess_is_skipped_and_the_rest_is_spoken() {
        let fallbacks = Fallbacks::guessing().expect("the weights are in the crate");
        let phonemizer = Phonemizer::new(fallbacks.american, fallbacks.british).expect("a phonemizer");
        let spoken =
            phonemizer.phonemize("She moved to 東京 in May.", Accent::American, &[]).expect("phonemes");
        assert!(spoken.words.len() >= 5, "{} words", spoken.words.len());
    }
}
