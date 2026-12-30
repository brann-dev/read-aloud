//! Has a text read as the app does, and writes what is needed to say how good that is. Nothing is played.
//!
//! ```text
//! cargo run --release -p readaloud-voices --example cuts -- LEVEL VOICE TEXT_FILE FOLDER
//! ```
//!
//! Into FOLDER go `run-N.wav`, everything that was said in one go as the engine made it; `N.wav`, each
//! sentence as the app gets it, with its number in the text; and `cuts.tsv`: run, sentence, the second in the
//! run that it was cut off at, the times of its words in N.wav (milliseconds, `start-end`), and its text.
//! READALOUD_MODELS is the folder of the voice files, and the others are as in `readaloud speak`.
//! `HURRY=1` asks for each sentence as somebody does who waits for it, `TOGETHER=0` for each by itself.

use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use readaloud_core::speech::{SpeechEngine, Speed, Stop, Utterance};
use readaloud_core::text::Passage;
use readaloud_core::wav::{self, Sound};
use readaloud_voices::levels::{self, Parts};
use readaloud_voices::{InOneGo, Neighbours, OnCard, Program, REST_AFTER, SAMPLE_RATE};

fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [level, voice, text, folder] = words.as_slice() else {
        return Err("LEVEL VOICE TEXT_FILE FOLDER".into());
    };
    let folder = Path::new(folder);
    std::fs::create_dir_all(folder)?;
    let models = PathBuf::from(std::env::var("READALOUD_MODELS")?);
    let (set, name) = levels::set(level).ok_or("it is ming or qwen")?;
    let parts = Parts::beside(&std::env::current_exe()?, "voice-library".into(), None);
    let program = Program {
        helper: parts.helper,
        library: parts.library,
        voices: models.join(name),
        driver_cache: Some(models.join("drivers")),
    };
    let engine =
        OnCard::new(set, program, Arc::default(), Arc::new(|_| {}), &Neighbours::default(), REST_AFTER)?;
    engine.get_ready(voice, &Stop::default())?;

    let passage = Passage::from_plain_text(std::fs::read_to_string(text)?, "en");
    let sentences: Vec<(String, usize)> = (passage.sentences().iter())
        .map(|sentence| (passage.sentence_text(sentence).to_string(), sentence.paragraph))
        .collect();
    let hurry = std::env::var_os("HURRY").is_some_and(|set| set == "1");
    let alone = std::env::var_os("TOGETHER").is_some_and(|set| set == "0");
    let patience = if hurry { Duration::from_millis(1500) } else { Duration::MAX };
    let mut table = String::new();
    let (mut run, mut last) = (0, Vec::new());
    let mut firsts = Vec::new();
    for (at, (text, paragraph)) in sentences.iter().enumerate() {
        let after = sentences[at + 1..].iter().take_while(|one| one.1 == *paragraph && !alone);
        let next: Vec<&str> = after.map(|one| one.0.as_str()).collect();
        let begun = Instant::now();
        let mut speaking = engine.begin_among(text, &next, voice, Speed::NORMAL)?;
        let mut whole = Utterance::nothing(SAMPLE_RATE);
        let mut first = None;
        while let Some(piece) = speaking.next(patience, &Stop::default())? {
            first.get_or_insert_with(|| begun.elapsed().as_secs_f64());
            whole.append(piece.utterance);
        }
        drop(speaking);
        let Some(InOneGo { sound, sentences: cut }) = engine.said_in_one_go().pop() else { continue };
        let texts: Vec<String> = cut.iter().map(|(text, _)| text.clone()).collect();
        if texts.first() != last.first() || cut.len() == 1 {
            run += 1;
            firsts.push(first.unwrap_or_default());
        }
        last = texts;
        let end = cut.iter().rev().find(|(cut, _)| cut == text).map_or(0, |(_, end)| *end);
        let times: Vec<String> =
            whole.words.iter().map(|word| format!("{}-{}", word.start_ms, word.end_ms)).collect();
        let end = end as f64 / f64::from(SAMPLE_RATE);
        writeln!(table, "{run}\t{at}\t{end:.3}\t{}\t{}", times.join(" "), text.replace(['\n', '\t'], " "))?;
        wav::write(
            &folder.join(format!("{at}.wav")),
            &Sound { samples: whole.samples, sample_rate: SAMPLE_RATE },
        )?;
        wav::write(
            &folder.join(format!("run-{run}.wav")),
            &Sound { samples: sound, sample_rate: SAMPLE_RATE },
        )?;
    }
    std::fs::write(folder.join("cuts.tsv"), table)?;
    firsts.sort_by(f64::total_cmp);
    println!(
        "{} sentences in {run} runs; first sound after {:.2} s (the middle one), {:.2} s at most; share {:?}",
        sentences.len(),
        firsts[firsts.len() / 2],
        firsts.last().copied().unwrap_or_default(),
        engine.pace().and_then(|pace| pace.share()),
    );
    Ok(())
}
