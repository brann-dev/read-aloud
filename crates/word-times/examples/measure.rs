//! How far off the times are, on speech whose every sound has a known time.
//!
//!     cargo run --release -p readaloud-word-times --example measure -- FOLDER
//!
//! FOLDER was made by the example `timed_sounds` of readaloud-core. Prints for each speed how far the
//! start of a word is from where the engine put it, for whole sentences and for the words that are told
//! of a sentence that is still being made; and how long it takes.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use readaloud_word_times::WordTimes;
use serde::Deserialize;

const RATE: u32 = 24_000;

#[derive(Deserialize)]
struct Line {
    row: usize,
    speed: String,
    sounds: Vec<(char, u32, u32)>,
    /// Start and end in the text, and in the sounds.
    words: Vec<(usize, usize, usize, usize)>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("usage: measure FOLDER")?;
    let folder = Path::new(&folder);
    let times = WordTimes::new();
    let mut whole: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    let mut so_far = Vec::new();
    let (mut took, mut sound_ms) = (Duration::ZERO, 0);
    for line in std::fs::read_to_string(folder.join("sounds.jsonl"))?.lines() {
        let line: Line = serde_json::from_str(line)?;
        let bytes = std::fs::read(folder.join(format!("{}.f32", line.row)))?;
        let samples: Vec<f32> =
            bytes.as_chunks::<4>().0.iter().map(|four| f32::from_le_bytes(*four)).collect();
        let said: Vec<String> = (line.words.iter())
            .map(|&(.., from, to)| line.sounds[from..to].iter().map(|(sound, ..)| *sound).collect())
            .collect();
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        let truth = |word: usize| i64::from(line.sounds[line.words[word].2].1);

        let begun = Instant::now();
        let found = times.of(&samples, RATE, &said);
        took += begun.elapsed();
        sound_ms += samples.len() as u64 * 1000 / u64::from(RATE);
        let errors = found.iter().enumerate().map(|(word, found)| i64::from(found.start_ms) - truth(word));
        whole.entry(line.speed.clone()).or_default().extend(errors);

        let part = &samples[..samples.len() / 2];
        let found = times.so_far(part, RATE, &said);
        so_far.extend(found.iter().enumerate().map(|(word, found)| i64::from(found.start_ms) - truth(word)));
    }
    for (speed, errors) in whole {
        report(&format!("{speed}x"), errors);
    }
    report("half of it", so_far);
    println!("{:.4} of the time that it lasts", took.as_secs_f64() * 1000.0 / sound_ms as f64);
    Ok(())
}

fn report(name: &str, errors: Vec<i64>) {
    let mut signed = errors.clone();
    signed.sort_unstable();
    let mut off: Vec<i64> = errors.iter().map(|error| error.abs()).collect();
    off.sort_unstable();
    let at = |list: &[i64], share: f64| list[((list.len() - 1) as f64 * share) as usize];
    println!(
        "{name:>10}: {} words, off by {} ms in the middle, {} for 95 in a hundred, {} for 99, {} at worst; they lie {:+} ms",
        off.len(),
        at(&off, 0.5),
        at(&off, 0.95),
        at(&off, 0.99),
        at(&off, 1.0),
        at(&signed, 0.5)
    );
}
