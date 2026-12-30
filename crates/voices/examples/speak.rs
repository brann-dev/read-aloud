//! Tries the helper for real: a text in, a sound file out, and how long everything took. Nothing is played.
//!
//! ```text
//! cargo run --release -p readaloud-voices --example speak -- --helper PROGRAM --library FOLDER --voices FOLDER cards
//! ... --engine ming --file NAME.gguf --card 0 --voice UK_George --out out.wav --text-file page.txt
//! ... --engine qwen --file NAME.gguf --card 0 --voice friend.wav --out out.wav --text-file page.txt
//! ```
//!
//! `--voice` is the name of a voice that is in the voice file, or a recording at 24,000 samples a second
//! with its words beside it, `friend.txt`. `--card none` has the processor do it. `--drivers FOLDER` is where
//! a driver keeps its work. `--stop-after SECONDS` leaves the text off after so long and says how soon the
//! next one is heard. `--times 2` reads it twice. `--again 3` asks for the third piece three times more, and
//! says whether the first of them is what was heard in the text. `--fetch ming`, `qwen-small` or `qwen-large`
//! first downloads that voice file into the folder.

use std::collections::HashMap;
use std::error::Error;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use readaloud_core::models::{self, Go};
use readaloud_core::speech::Stop;
use readaloud_core::wav::{self, Sound};
use readaloud_voices::{
    EngineKind, Patience, Program, SAMPLE_RATE, Speaker, Voice, VoiceFile, VoiceSource, VoicesError, files,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut words = std::env::args().skip(1);
    let mut given = HashMap::new();
    let mut only_cards = false;
    while let Some(word) = words.next() {
        match word.strip_prefix("--") {
            Some(name) => drop(given.insert(name.to_string(), words.next().ok_or("a value is missing")?)),
            None => only_cards = word == "cards",
        }
    }
    let wanted = |name: &str| given.get(name).cloned().ok_or(format!("--{name} is missing"));
    let program = Program {
        helper: wanted("helper")?.into(),
        library: wanted("library")?.into(),
        voices: wanted("voices")?.into(),
        driver_cache: given.get("drivers").map(PathBuf::from),
    };
    if let Some(name) = given.get("fetch") {
        fetch(name, &program.voices)?;
    }
    let begun = Instant::now();
    let speaker = Speaker::new(program, Patience::default(), move |step| {
        println!("{:6.2} s  getting ready: {step:?}", begun.elapsed().as_secs_f32());
    });
    let cards = speaker.cards();
    println!("{:6.2} s  cards: {cards:?}", begun.elapsed().as_secs_f32());
    if only_cards {
        return Ok(());
    }

    let engine = match wanted("engine")?.as_str() {
        "ming" => EngineKind::Ming,
        "qwen" => EngineKind::Qwen,
        other => return Err(format!("there is no engine {other}").into()),
    };
    let card = match wanted("card")?.as_str() {
        "none" => None,
        number => Some(number.parse()?),
    };
    let file = VoiceFile { engine, file: wanted("file")?, card };
    let voice = Voice { id: "it".into(), from: source(&wanted("voice")?)? };
    let text = match given.get("text-file") {
        Some(file) => std::fs::read_to_string(file)?,
        None => wanted("text")?,
    };
    speaker.open(file, vec![voice], "it", &Stop::default())?;
    println!("{:6.2} s  ready", begun.elapsed().as_secs_f32());

    if let Some(seconds) = given.get("stop-after") {
        return stopped(&speaker, &text, Duration::from_secs_f32(seconds.parse()?));
    }
    if let Some(piece) = given.get("again") {
        return again(&speaker, &text, piece.parse()?);
    }
    let times = given.get("times").map_or(Ok(1), |times| times.parse())?;
    for _ in 0..times {
        match (read(&speaker, &text), given.get("out")) {
            (Ok(samples), Some(out)) => {
                wav::write(Path::new(out), &Sound { samples, sample_rate: SAMPLE_RATE })?;
            }
            (Ok(_), None) => {}
            // The next time shows whether it recovers.
            (Err(error), _) => println!("{:6.2} s  FAILED: {error}", begun.elapsed().as_secs_f32()),
        }
    }
    Ok(())
}

fn fetch(name: &str, folder: &Path) -> Result<(), Box<dyn Error>> {
    let known = match name {
        "ming" => files::ming(),
        "qwen-small" => files::qwen_small(),
        "qwen-large" => files::qwen_large(),
        other => return Err(format!("there is no voice file {other}").into()),
    };
    let begun = Instant::now();
    models::fetch_all(std::slice::from_ref(&known.asset), folder, 3, &mut |_, _| Go::On)?;
    println!("{} is there after {:.0} s", known.asset.file, begun.elapsed().as_secs_f32());
    Ok(())
}

fn source(voice: &str) -> Result<VoiceSource, Box<dyn Error>> {
    let file = Path::new(voice);
    if file.extension().is_none() {
        return Ok(VoiceSource::BuiltIn(voice.to_string()));
    }
    let sound = wav::read(file)?;
    if sound.sample_rate != SAMPLE_RATE {
        return Err(format!("the recording is at {} and not {SAMPLE_RATE}", sound.sample_rate).into());
    }
    let words = std::fs::read_to_string(file.with_extension("txt"))?.trim().to_string();
    Ok(VoiceSource::Recording { samples: sound.samples, words })
}

fn read(speaker: &Speaker, text: &str) -> Result<Vec<f32>, VoicesError> {
    let begun = Instant::now();
    let mut reading = speaker.speak(text, "it")?;
    let (mut samples, mut first, mut dry) = (Vec::new(), None, Duration::ZERO);
    let mut piece_from = 0;
    while let Some(part) = reading.next_part(&Stop::default())? {
        // How long a player would have had to wait before it begins, never to run out of sound.
        let heard = Duration::from_secs_f64(samples.len() as f64 / f64::from(SAMPLE_RATE));
        dry = dry.max(begun.elapsed().saturating_sub(heard));
        if !part.samples.is_empty() {
            first.get_or_insert_with(|| begun.elapsed());
        }
        if part.begins {
            piece_from = samples.len();
        }
        samples.extend(&part.samples);
        if part.ends {
            let seconds = |samples: usize| samples as f32 / SAMPLE_RATE as f32;
            let (from, to) = (seconds(piece_from), seconds(samples.len()));
            println!("          {from:7.2} to {to:7.2} s: {}", start_of(&text[part.text]));
        }
    }
    let (took, long) = (begun.elapsed().as_secs_f32(), samples.len() as f32 / SAMPLE_RATE as f32);
    println!(
        "read {long:.1} s of speech in {took:.1} s ({:.3} of its length), first sound after {:.2} s, never dry after {:.2} s",
        took / long,
        first.unwrap_or_default().as_secs_f32(),
        dry.as_secs_f32()
    );
    Ok(samples)
}

fn stopped(speaker: &Speaker, text: &str, after: Duration) -> Result<(), Box<dyn Error>> {
    let stop = Stop::default();
    let mut reading = speaker.speak(text, "it")?;
    let ended = std::thread::scope(|scope| {
        let asked = scope.spawn(|| {
            std::thread::sleep(after);
            let asked = Instant::now();
            stop.ask();
            asked
        });
        let how = loop {
            match reading.next_part(&stop) {
                Ok(Some(_)) => {}
                other => break other.map(|_| ()),
            }
        };
        println!("left off: {how:?}");
        asked.join().map(|asked| asked.elapsed())
    });
    drop(reading);
    let ended = ended.map_err(|_| "the thread that asks has failed")?;
    println!("{:.3} s after it was asked to", ended.as_secs_f32());
    read(speaker, "And this is what comes next.")?;
    Ok(())
}

fn again(speaker: &Speaker, text: &str, number: usize) -> Result<(), Box<dyn Error>> {
    let mut pieces: Vec<(Range<usize>, Vec<f32>)> = Vec::new();
    let mut reading = speaker.speak(text, "it")?;
    while let Some(part) = reading.next_part(&Stop::default())? {
        if part.begins {
            pieces.push((part.text, Vec::new()));
        }
        if let Some((_, samples)) = pieces.last_mut() {
            samples.extend(&part.samples);
        }
    }
    drop(reading);
    let (piece, heard) =
        number.checked_sub(1).and_then(|at| pieces.get(at)).ok_or("there is no such piece")?;
    println!("piece {number} of {}: {}", pieces.len(), start_of(&text[piece.clone()]));
    for take in 0..3 {
        let begun = Instant::now();
        let mut samples = Vec::new();
        let mut reading = speaker.speak_again(text, piece.clone(), "it", take)?;
        while let Some(part) = reading.next_part(&Stop::default())? {
            samples.extend(part.samples);
        }
        println!(
            "take {take}: {:.2} s of speech in {:.2} s, {}",
            samples.len() as f32 / SAMPLE_RATE as f32,
            begun.elapsed().as_secs_f32(),
            if samples == *heard {
                "the same as in the text, to the sample"
            } else {
                "another than in the text"
            }
        );
    }
    Ok(())
}

fn start_of(text: &str) -> String {
    text.chars().take(50).collect::<String>().replace('\n', " ")
}
