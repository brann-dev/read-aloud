//! `readaloud`: the core without the window, for trying things and for measurements.
//!
//!     readaloud fetch                       download the voices
//!     readaloud voices                      list them
//!     readaloud speak [--voice ID] [--speed N] [--out FILE.wav] [--words] [--loudness DB] TEXT
//!     readaloud speak [...] --file TEXT_FILE
//!     readaloud play [--voice ID] [--speed N] (TEXT | --file TEXT_FILE)     through the speakers
//!
//! The voices are kept in `vendor/models` of this repository, or in the folder named by
//! READALOUD_MODELS. ONNX Runtime is the library that `scripts/fetch-onnxruntime.mjs`
//! put into `src-tauri/resources/onnxruntime`, or the file named by READALOUD_ONNXRUNTIME.
//! READALOUD_THREADS sets how many processor threads a sentence may use, for measurements.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use readaloud_core::loudness::{loudness, peak};
use readaloud_core::models::{self, Go};
use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::kokoro::{Fallbacks, Kokoro, KokoroFiles};
use readaloud_core::speech::{SpeechEngine, Speed, Utterance};
use readaloud_core::text::Passage;
use readaloud_core::wav::{self, Sound};
use readaloud_player::{Line, Output, Player, Report, Speakers, Status};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        Some("fetch") => fetch(),
        Some("voices") => voices(),
        Some("speak") => speak(&arguments[1..]),
        Some("play") => play(&arguments[1..]),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage: readaloud fetch | voices
       readaloud speak [--voice ID] [--speed N] [--out FILE.wav] [--words] [--loudness DB]
                       (TEXT | --file FILE)
       readaloud play [--voice ID] [--speed N] (TEXT | --file FILE)";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn models_folder() -> PathBuf {
    std::env::var_os("READALOUD_MODELS")
        .map_or_else(|| repository().join("vendor").join("models"), PathBuf::from)
}

fn fetch() -> Result<(), String> {
    let folder = models_folder();
    let assets = models::kokoro();
    let mut shown = u64::MAX;
    let result = models::fetch_all(&assets, &folder, 3, &mut |done, total| {
        let megabytes = done / 1_000_000;
        if megabytes != shown {
            shown = megabytes;
            eprint!("\r{megabytes} of {} MB", total / 1_000_000);
            let _ = std::io::stderr().flush();
        }
        Go::On
    });
    eprintln!();
    result.map_err(|error| error.to_string())?;
    println!("The voices are in {}", folder.display());
    Ok(())
}

fn engine() -> Result<Kokoro, String> {
    let library = std::env::var_os("READALOUD_ONNXRUNTIME").map_or_else(
        || {
            repository()
                .join("src-tauri")
                .join("resources")
                .join("onnxruntime")
                .join(OnnxRuntime::library_file_name())
        },
        PathBuf::from,
    );
    let runtime = OnnxRuntime::load(&library)
        .map_err(|error| format!("{error}\nRun: node scripts/fetch-onnxruntime.mjs"))?;
    let folder = models_folder().join(models::KOKORO_FOLDER);
    let files = KokoroFiles { model: folder.join(models::KOKORO_MODEL), voices: folder.join("voices") };
    let threads = std::env::var("READALOUD_THREADS")
        .ok()
        .and_then(|threads| threads.parse().ok())
        .unwrap_or_else(Kokoro::sensible_threads);
    let fallbacks = Fallbacks::guessing().map_err(|error| error.to_string())?;
    Kokoro::load(&files, runtime, fallbacks, threads)
        .map_err(|error| format!("{error}\nRun: readaloud fetch"))
}

fn voices() -> Result<(), String> {
    for voice in engine()?.voices() {
        println!("{:<12} {:<10} {:?}, {:?}", voice.id, voice.name, voice.accent, voice.speaker);
    }
    Ok(())
}

struct Options {
    voice: String,
    speed: Speed,
    out: PathBuf,
    show_words: bool,
    /// How loud the whole file is to be, where that is not left to the voice's own gain.
    loudness: Option<f64>,
    passage: Passage,
}

fn options(arguments: &[String]) -> Result<Options, String> {
    let mut voice = "af_heart".to_string();
    let mut speed = Speed::NORMAL;
    let mut out = PathBuf::from("out.wav");
    let mut show_words = false;
    let mut loudness = None;
    let mut text = None;
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let mut value = |name: &str| rest.next().cloned().ok_or(format!("{name} needs a value"));
        match argument.as_str() {
            "--voice" => voice = value("--voice")?,
            "--speed" => {
                let given = value("--speed")?;
                let factor: f64 = given.parse().map_err(|_| format!("--speed {given} is not a number"))?;
                speed = Speed::try_from(factor).map_err(|error| error.to_string())?;
            }
            "--out" => out = PathBuf::from(value("--out")?),
            "--words" => show_words = true,
            "--loudness" => {
                let given = value("--loudness")?;
                let decibels = given.parse().map_err(|_| format!("--loudness {given} is not a number"))?;
                loudness = Some(decibels);
            }
            "--file" => {
                let path = value("--file")?;
                text = Some(std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?);
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}\n{USAGE}"));
            }
            other => text = Some(other.to_string()),
        }
    }
    let passage = Passage::from_plain_text(text.ok_or(USAGE)?, "en");
    if passage.is_empty() {
        return Err("there are no words in this to read".to_string());
    }
    Ok(Options { voice, speed, out, show_words, loudness, passage })
}

/// Plays through the speakers, as the app does, and says which sentence is being heard.
fn play(arguments: &[String]) -> Result<(), String> {
    let Options { voice, speed, passage, .. } = options(arguments)?;
    let engine = Arc::new(engine()?);
    let lines: Vec<Line> = (passage.sentences().iter())
        .map(|sentence| Line {
            text: passage.sentence_text(sentence).to_string(),
            pause_after_ms: 0,
            chapter: 0,
        })
        .collect();
    let texts: Vec<String> = lines.iter().map(|line| line.text.clone()).collect();

    let (tell, heard) = std::sync::mpsc::channel();
    let open = || Speakers::open().map(|speakers| Box::new(speakers) as Box<dyn Output>);
    let player = Player::start(open, voice, move |report: Report<'_>| {
        if let Report::Status(_, status) = report {
            let _ = tell.send(status.clone());
        }
    });
    player.set_engine(engine);
    player.set_speed(speed);
    player.load(lines, 0);
    player.play(None);
    let started = Instant::now();
    for status in heard {
        let at = started.elapsed().as_secs_f64();
        match status {
            Status::Preparing { sentence } => eprintln!("{at:7.2}  getting sentence {} ready", sentence + 1),
            Status::Playing(spoken) => {
                let text = texts.get(spoken.sentence).map_or("", String::as_str);
                println!("{at:7.2}  {:5.2} s  {text}", f64::from(spoken.duration_ms) / 1000.0);
            }
            Status::Finished => return Ok(()),
            Status::Failed { problem, .. } => return Err(problem.to_string()),
            Status::Idle | Status::Paused(_) => {}
        }
    }
    Ok(())
}

fn speak(arguments: &[String]) -> Result<(), String> {
    let Options { voice, speed, out, show_words, loudness: wanted, passage } = options(arguments)?;

    let started = Instant::now();
    let engine = engine()?;
    let loaded = started.elapsed();

    let mut samples = Vec::new();
    let mut work = 0.0;
    let mut first = None;
    for sentence in passage.sentences() {
        let words = passage.sentence_text(sentence);
        let started = Instant::now();
        let utterance: Utterance = engine.speak(words, &voice, speed).map_err(|error| error.to_string())?;
        let took = started.elapsed().as_secs_f64();
        work += took;
        first.get_or_insert(took);
        for word in &utterance.skipped {
            eprintln!("no pronunciation for: {word}");
        }
        if show_words {
            let offset = samples.len() as f64 / f64::from(engine.sample_rate());
            for word in &utterance.words {
                println!(
                    "{:8.2} {:8.2}  {}",
                    offset + f64::from(word.start_ms) / 1000.0,
                    offset + f64::from(word.end_ms) / 1000.0,
                    &words[word.text.clone()]
                );
            }
        }
        samples.extend_from_slice(&utterance.samples);
    }
    if let Some(wanted) = wanted {
        let sample_rate = engine.sample_rate();
        let mut whole = Utterance { samples, sample_rate, words: Vec::new(), skipped: Vec::new() };
        whole.bring_to(wanted).ok_or("it is too short to have a loudness")?;
        samples = whole.samples;
    }
    let seconds = samples.len() as f64 / f64::from(engine.sample_rate());
    let loud = loudness(&samples, engine.sample_rate()).map_or("none".to_string(), |db| format!("{db:.1}"));
    let peak = peak(&samples);
    let sound = Sound { samples, sample_rate: engine.sample_rate() };
    wav::write(&out, &sound).map_err(|error| format!("{}: {error}", out.display()))?;
    eprintln!(
        "{} sentences, {seconds:.1} s of speech in {work:.1} s (real-time factor {:.3}); first sentence after {:.2} s; engine loaded in {:.2} s; loudness {loud}, peak {peak:.2}; {}",
        passage.sentences().len(),
        work / seconds.max(0.001),
        first.unwrap_or_default(),
        loaded.as_secs_f64(),
        engine.id(),
    );
    println!("{}", out.display());
    Ok(())
}
