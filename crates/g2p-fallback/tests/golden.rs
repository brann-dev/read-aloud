//! The network must say what the Python model says, for every word in the golden files.
//! tools/make_golden.py makes them.

use readaloud_g2p_fallback::{Accent, NeuralG2p};
use serde::Deserialize;

#[derive(Deserialize)]
struct Entry {
    word: String,
    phonemes: String,
}

fn check(accent: Accent, golden: &str) {
    let entries: Vec<Entry> = serde_json::from_str(golden).unwrap();
    assert!(entries.len() >= 400, "only {} words", entries.len());
    let g2p = NeuralG2p::new(accent).unwrap();
    let mut wrong = Vec::new();
    for Entry { word, phonemes } in &entries {
        let answer = g2p.phonemize(word);
        if answer.as_ref() != Ok(phonemes) {
            wrong.push(format!("{word:?}: {answer:?}, not {phonemes:?}"));
        }
    }
    println!("{accent:?}: {} of {} equal", entries.len() - wrong.len(), entries.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn american_equals_the_python_model() {
    check(Accent::American, include_str!("golden_us.json"));
}

#[test]
fn british_equals_the_python_model() {
    check(Accent::British, include_str!("golden_gb.json"));
}
