//! `readaloud`: the core without the window, for trying things and for measurements.
//!
//!     readaloud fetch [LEVEL]               download the voices, and those of another set
//!     readaloud voices [--level ID]         list them
//!     readaloud speak [--voice ID] [--speed N] [--out FILE.wav] [--words] [--loudness DB] TEXT
//!     readaloud speak [...] --file TEXT_FILE
//!     readaloud speak --pieces [...]        cut as after Play, for somebody who is waiting
//!     readaloud play [--voice ID] [--speed N] (TEXT | --file TEXT_FILE)     through the speakers
//!     readaloud wait [--voice ID] [--speed N] (TEXT | --file TEXT_FILE)     how long until it speaks
//!     readaloud sounds [--british] [--like WORD=SAID]... (TEXT | --file TEXT_FILE)
//!                                           how each word is said, in Kokoro's own letters
//!
//! The voices are kept in `vendor/models` of this repository, or in the folder named by
//! READALOUD_MODELS. ONNX Runtime is the library that `scripts/fetch-onnxruntime.mjs`
//! put into `src-tauri/resources/onnxruntime`, or the file named by READALOUD_ONNXRUNTIME.
//! READALOUD_THREADS sets how many processor threads a sentence may use, for measurements.
//! `voices`, `speak`, `play` and `wait` take `--level ID`, one of the sets of voices
//! (`readaloud_voices::levels`): "standard" where none is given, "storyteller", "better", "ming" or "qwen".
//! Without `--voice` the first of its voices speaks. The last two need a graphics card and the program
//! `read-aloud-voices` beside this one (`cargo build --release -p readaloud-helper --features engine`, and
//! `node scripts/build-voices.mjs` for its library). READALOUD_VOICES_CARD names the card, by a part of its name.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use readaloud_core::levels::{Given, Level, News, OnNews, STANDARD, sensible_threads};
use readaloud_core::loudness::{loudness, peak};
use readaloud_core::models::{self, Go};
use readaloud_core::narrate::{Ahead, Narration, Next, Sentence};
use readaloud_core::pauses;
use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::kokoro::{Fallbacks, Sounds};
use readaloud_core::speech::{
    Accent, OwnWord, SpeechEngine, Speed, Stop, Utterance, phonon, rest_of_paragraph,
    speak_among_unless_stopped,
};
use readaloud_core::text::Passage;
use readaloud_core::wav::{self, Sound};
use readaloud_player::{Line, Output, Player, Report, Silent, Speakers, Status};
use readaloud_voices::levels::{self, Parts};

fn threads() -> usize {
    let asked = std::env::var("READALOUD_THREADS").ok().and_then(|threads| threads.parse().ok());
    asked.unwrap_or_else(sensible_threads)
}

fn main() -> ExitCode {
    // First of all, while there is no other thread.
    phonon::use_threads(threads());
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        Some("fetch") => fetch(arguments.get(1).map(String::as_str)),
        Some("voices") => voices(&arguments[1..]),
        Some("speak") => speak(&arguments[1..]),
        Some("play") => play(&arguments[1..]),
        Some("wait") => wait(&arguments[1..]),
        Some("sounds") => sounds(&arguments[1..]),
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

const USAGE: &str = "usage: readaloud fetch [LEVEL] | voices [--level ID]
       readaloud speak [--level ID] [--voice ID] [--speed N] [--out FILE.wav] [--words]
                       [--loudness DB] [--pieces] (TEXT | --file FILE)
       readaloud play [--level ID] [--voice ID] [--speed N] (TEXT | --file FILE)
       readaloud wait [--level ID] [--voice ID] [--speed N] (TEXT | --file FILE)
       readaloud sounds [--british] [--like WORD=SAID]... (TEXT | --file FILE)";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn models_folder() -> PathBuf {
    std::env::var_os("READALOUD_MODELS")
        .map_or_else(|| repository().join("vendor").join("models"), PathBuf::from)
}

/// The program that speaks on a graphics card is beside this one, once it was built.
fn parts() -> Parts {
    let library = repository().join("src-tauri").join("resources").join("voice-library");
    let running = std::env::current_exe().unwrap_or_default();
    Parts::beside(&running, library, Some(models_folder().join("drivers")))
}

fn level(id: &str) -> Result<Level, String> {
    let known = levels::all(&parts());
    let ids: Vec<&str> = known.iter().map(|level| level.id).collect();
    let refused = format!("there is no level {id}: it is one of {}", ids.join(", "));
    known.into_iter().find(|level| level.id == id).ok_or(refused)
}

fn fetch(better: Option<&str>) -> Result<(), String> {
    let folder = models_folder();
    let mut assets = level(STANDARD)?.assets;
    if let Some(id) = better.filter(|id| *id != STANDARD) {
        assets.extend(level(id)?.assets);
    }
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

fn engine(level: &Level) -> Result<Arc<dyn SpeechEngine>, String> {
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
    OnnxRuntime::load(&library)
        .map_err(|error| format!("{error}\nRun: node scripts/fetch-onnxruntime.mjs"))?;
    let own_words = Arc::default();
    let begun = Instant::now();
    let news: OnNews = Arc::new(move |news| {
        let at = begun.elapsed().as_secs_f64();
        match news {
            News::GettingReady { first: true } => {
                eprintln!("{at:7.2}  getting the voices ready, which takes longer this first time");
            }
            News::GettingReady { first: false } => eprintln!("{at:7.2}  getting the voices ready"),
            News::Ready => eprintln!("{at:7.2}  they are ready"),
            News::Unavailable { lacks, reason } => {
                eprintln!("{at:7.2}  they cannot speak ({lacks:?}): {reason}")
            }
        }
    });
    (level.open)(&Given {
        files: &models_folder(),
        library: &library,
        threads: threads(),
        own_words: &own_words,
        news: &news,
    })
    .map_err(|error| format!("{error}\nRun: readaloud fetch {}", level.id))
}

fn voices(arguments: &[String]) -> Result<(), String> {
    let level = match arguments {
        [] => level(STANDARD)?,
        [option, id] if option == "--level" => level(id)?,
        _ => return Err(USAGE.to_string()),
    };
    for voice in engine(&level)?.voices() {
        println!("{:<12} {:<10} {:?}, {:?}", voice.id, voice.name, voice.accent, voice.speaker);
    }
    Ok(())
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

/// Prints every word with its sounds. `--like Nguyen=win` is what somebody would type in the app.
fn sounds(arguments: &[String]) -> Result<(), String> {
    let mut accent = Accent::American;
    let mut own = Vec::new();
    let mut text = None;
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let mut value = |name: &str| rest.next().cloned().ok_or(format!("{name} needs a value"));
        match argument.as_str() {
            "--british" => accent = Accent::British,
            "--like" => {
                let typed = value("--like")?;
                let (word, said) = typed.split_once('=').ok_or("--like needs WORD=SAID")?;
                own.push(OwnWord::new(word, said).map_err(|error| error.to_string())?);
            }
            "--file" => text = Some(read(&value("--file")?)?),
            other if other.starts_with("--") => return Err(format!("unknown option {other}\n{USAGE}")),
            other => text = Some(other.to_string()),
        }
    }
    let passage = Passage::from_plain_text(text.ok_or(USAGE)?, "en");
    let fallbacks = Fallbacks::guessing().map_err(|error| error.to_string())?;
    let sounds = Sounds::new(fallbacks).map_err(|error| error.to_string())?;
    for sentence in passage.sentences() {
        let sentence = passage.sentence_text(sentence);
        for (word, said) in sounds.of(sentence, accent, &own).map_err(|error| error.to_string())? {
            println!("{}\t{said}", &sentence[word]);
        }
    }
    Ok(())
}

struct Options {
    level: Level,
    voice: String,
    speed: Speed,
    out: PathBuf,
    show_words: bool,
    pieces: bool,
    /// How loud the whole file is to be, where that is not left to the voice's own gain.
    loudness: Option<f64>,
    passage: Passage,
}

fn options(arguments: &[String]) -> Result<Options, String> {
    let mut level = level(STANDARD)?;
    let mut voice = None;
    let mut speed = Speed::NORMAL;
    let mut out = PathBuf::from("out.wav");
    let mut show_words = false;
    let mut pieces = false;
    let mut loudness = None;
    let mut text = None;
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let mut value = |name: &str| rest.next().cloned().ok_or(format!("{name} needs a value"));
        match argument.as_str() {
            "--level" => level = self::level(&value("--level")?)?,
            "--voice" => voice = Some(value("--voice")?),
            "--speed" => {
                let given = value("--speed")?;
                let factor: f64 = given.parse().map_err(|_| format!("--speed {given} is not a number"))?;
                speed = Speed::try_from(factor).map_err(|error| error.to_string())?;
            }
            "--out" => out = PathBuf::from(value("--out")?),
            "--words" => show_words = true,
            "--pieces" => pieces = true,
            "--loudness" => {
                let given = value("--loudness")?;
                let decibels = given.parse().map_err(|_| format!("--loudness {given} is not a number"))?;
                loudness = Some(decibels);
            }
            "--file" => {
                text = Some(read(&value("--file")?)?);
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
    let voice = voice.unwrap_or_else(|| level.voices[0].id.clone());
    Ok(Options { level, voice, speed, out, show_words, pieces, loudness, passage })
}

/// Plays through the speakers, as the app does, and says which sentence is being heard.
fn play(arguments: &[String]) -> Result<(), String> {
    let Options { level, voice, speed, passage, .. } = options(arguments)?;
    let engine = engine(&level)?;
    let lines = lines(&passage);
    let texts: Vec<String> = lines.iter().map(|line| line.text.clone()).collect();

    let (tell, heard) = channel();
    let open = || Speakers::open().map(|speakers| Box::new(speakers) as Box<dyn Output>);
    let player = Player::start(open, voice.clone(), move |report: Report<'_>| {
        if let Report::Status(_, status) = report {
            let _ = tell.send(status.clone());
        }
    });
    player.set_engine(engine, voice);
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

/// With the silences that the app leaves. A plain text does not say which of its lines are headings.
fn lines(passage: &Passage) -> Vec<Line> {
    let pauses = pauses::after_each(&passage.standings(0, &[]).collect::<Vec<_>>());
    let sentences = passage.sentences();
    let line = |(at, pause_after_ms): (usize, u32)| {
        let text = passage.sentence_text(&sentences[at]).to_string();
        let goes_on = sentences.get(at + 1).is_some_and(|next| next.paragraph == sentences[at].paragraph);
        Line { text, pause_after_ms, goes_on, chapter: 0 }
    };
    pauses.into_iter().enumerate().map(line).collect()
}

/// How often each wait is measured. The one in the middle is given.
const TRIES: usize = 5;
/// The time between two presses of somebody who skips quickly.
const PRESS_EVERY: Duration = Duration::from_millis(250);

/// Says how long somebody would wait from Play to the first sound, for each sentence, and after
/// three quick skips over the longest of them. Nothing is heard.
fn wait(arguments: &[String]) -> Result<(), String> {
    let Options { level, voice, speed, passage, .. } = options(arguments)?;
    let (tell, heard) = channel();
    let open = || Ok(Box::new(Silent::new(1.0)) as Box<dyn Output>);
    let player = Player::start(open, voice.clone(), move |report: Report<'_>| {
        if let Report::Status(_, status) = report {
            let _ = tell.send((Instant::now(), status.clone()));
        }
    });
    player.set_engine(engine(&level)?, voice);
    player.set_speed(speed);

    let lines = lines(&passage);
    let words = |line: &Line| line.text.split_whitespace().count();
    println!("words  from Play to the first sound");
    for line in &lines {
        let waited = in_the_middle(|| {
            player.load(vec![line.clone()], 0);
            let asked = Instant::now();
            player.play(None);
            let begun = until_heard(&heard, 0)?;
            stop(&player, &heard)?;
            Ok(begun - asked)
        })?;
        println!("{:5}  {:.2} s", words(line), waited.as_secs_f64());
    }

    let Some(longest) = (0..lines.len()).max_by_key(|&line| words(&lines[line])) else { return Ok(()) };
    if longest > 0 && longest + 1 < lines.len() {
        let waited = in_the_middle(|| {
            player.load(lines.clone(), longest);
            player.play(None);
            for step in [longest - 1, longest] {
                std::thread::sleep(PRESS_EVERY);
                player.play(Some(step));
            }
            std::thread::sleep(PRESS_EVERY);
            let asked = Instant::now();
            player.play(Some(longest + 1));
            let begun = until_heard(&heard, longest + 1)?;
            stop(&player, &heard)?;
            Ok(begun - asked)
        })?;
        println!(
            "after three quick skips over the one of {} words, to one of {}: {:.2} s",
            words(&lines[longest]),
            words(&lines[longest + 1]),
            waited.as_secs_f64()
        );
    }
    Ok(())
}

fn in_the_middle(measure: impl Fn() -> Result<Duration, String>) -> Result<Duration, String> {
    let mut tries = (0..TRIES).map(|_| measure()).collect::<Result<Vec<_>, _>>()?;
    tries.sort_unstable();
    tries.get(TRIES / 2).copied().ok_or_else(|| "nothing was measured".to_string())
}

fn until_heard(heard: &Receiver<(Instant, Status)>, sentence: usize) -> Result<Instant, String> {
    for (at, status) in heard {
        match status {
            Status::Playing(spoken) if spoken.sentence == sentence => return Ok(at),
            Status::Failed { problem, .. } => return Err(problem.to_string()),
            _ => {}
        }
    }
    Err("the player has ended".to_string())
}

/// Takes the text away, and waits until nothing is said about it any more and the engine has
/// nothing left to do for it.
fn stop(player: &Player, heard: &Receiver<(Instant, Status)>) -> Result<(), String> {
    player.load(Vec::new(), 0);
    heard.iter().find(|(_, status)| *status == Status::Idle).ok_or("the player has ended")?;
    std::thread::sleep(PRESS_EVERY);
    Ok(())
}

/// Speaks every sentence as it is made for somebody who has just pressed Play and listens, and
/// says of each piece when it was there. It does not take as long as listening does.
fn in_pieces(engine: Arc<dyn SpeechEngine>, options: &Options) -> Result<Vec<Utterance>, String> {
    let sentence = |line: Line| Sentence { text: line.text, goes_on: line.goes_on };
    let texts = lines(&options.passage).into_iter().map(sentence).collect();
    // Far enough ahead for all of it: what is taken here is heard later.
    let ahead = Ahead { sentences: usize::MAX, sound: Duration::ZERO };
    let started = Instant::now();
    let narration = Narration::start(engine, texts, 0, options.voice.clone(), options.speed, ahead);
    let mut spoken: Vec<Utterance> = Vec::new();
    // When everything that was made has been heard.
    let mut silent_at: Option<Instant> = None;
    let mut whole = true;
    loop {
        let unheard = silent_at.map_or(Duration::ZERO, |end| end.saturating_duration_since(Instant::now()));
        narration.note_unheard(unheard);
        // Short, so that it is said again soon how much is left.
        let prepared = match narration.next(Duration::from_millis(20)) {
            Next::NotYet => continue,
            Next::Finished => return Ok(spoken),
            Next::Ready(prepared) => prepared,
        };
        let piece = prepared.result.map_err(|error| error.to_string())?;
        let length = Duration::from_millis(piece.utterance.duration_ms().into());
        let now = Instant::now();
        let late = silent_at.map_or(Duration::ZERO, |end| now.saturating_duration_since(end));
        eprintln!(
            "sentence {:3}: {:6.2} s{} there after {:6.2} s{}",
            prepared.sentence + 1,
            length.as_secs_f64(),
            if piece.rest_ms.is_none() { "," } else { " and more to come," },
            (now - started).as_secs_f64(),
            if late.is_zero() { String::new() } else { format!(", {:.2} s late", late.as_secs_f64()) }
        );
        silent_at = Some(silent_at.map_or(now, |end| end.max(now)) + length);
        if whole {
            spoken.push(piece.utterance);
        } else if let Some(begun) = spoken.last_mut() {
            begun.append(piece.utterance);
        }
        whole = piece.rest_ms.is_none();
    }
}

fn whole(engine: &dyn SpeechEngine, options: &Options) -> Result<Vec<Utterance>, String> {
    let started = Instant::now();
    let mut spoken = Vec::new();
    let lines = lines(&options.passage);
    for (at, line) in lines.iter().enumerate() {
        let next = rest_of_paragraph(&lines, at, |line| line.text.as_str(), |line| line.goes_on);
        let (voice, speed) = (&options.voice, options.speed);
        let said = speak_among_unless_stopped(engine, &line.text, &next, voice, speed, &Stop::default());
        spoken.push(said.map_err(|error| error.to_string())?);
        if spoken.len() == 1 {
            eprintln!("first sentence after {:.2} s", started.elapsed().as_secs_f64());
        }
    }
    Ok(spoken)
}

fn speak(arguments: &[String]) -> Result<(), String> {
    let options = options(arguments)?;
    let started = Instant::now();
    let engine = engine(&options.level)?;
    let loaded = started.elapsed();

    let started = Instant::now();
    let spoken =
        if options.pieces { in_pieces(engine.clone(), &options)? } else { whole(&*engine, &options)? };
    let work = started.elapsed().as_secs_f64();

    let mut samples = Vec::new();
    let lines = lines(&options.passage);
    for ((sentence, line), utterance) in options.passage.sentences().iter().zip(lines).zip(spoken) {
        for word in &utterance.skipped {
            eprintln!("no pronunciation for: {word}");
        }
        if options.show_words {
            let text = options.passage.sentence_text(sentence);
            let offset = samples.len() as f64 / f64::from(engine.sample_rate());
            for word in &utterance.words {
                println!(
                    "{:8.2} {:8.2}  {}",
                    offset + f64::from(word.start_ms) / 1000.0,
                    offset + f64::from(word.end_ms) / 1000.0,
                    &text[word.text.clone()]
                );
            }
        }
        samples.extend_from_slice(&utterance.samples);
        if !utterance.samples.is_empty() {
            let pause_ms = options.speed.shorten(line.pause_after_ms) as usize;
            samples.resize(samples.len() + pause_ms * engine.sample_rate() as usize / 1000, 0.0);
        }
    }
    if let Some(wanted) = options.loudness {
        let sample_rate = engine.sample_rate();
        let mut whole = Utterance { samples, sample_rate, words: Vec::new(), skipped: Vec::new() };
        whole.bring_to(wanted).ok_or("it is too short to have a loudness")?;
        samples = whole.samples;
    }
    let seconds = samples.len() as f64 / f64::from(engine.sample_rate());
    let loud = loudness(&samples, engine.sample_rate()).map_or("none".to_string(), |db| format!("{db:.1}"));
    let peak = peak(&samples);
    let sound = Sound { samples, sample_rate: engine.sample_rate() };
    wav::write(&options.out, &sound).map_err(|error| format!("{}: {error}", options.out.display()))?;
    eprintln!(
        "{} sentences, {seconds:.1} s of speech in {work:.1} s (real-time factor {:.3}); engine loaded in {:.2} s; loudness {loud}, peak {peak:.2}; {}",
        options.passage.sentences().len(),
        work / seconds.max(0.001),
        loaded.as_secs_f64(),
        engine.id(),
    );
    println!("{}", options.out.display());
    Ok(())
}
