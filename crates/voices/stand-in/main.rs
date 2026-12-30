//! Plays the helper in the tests of this crate: the same protocol, no card, and a hum for a voice. What is
//! wrong with it is the name of the folder that it is given for its library.

#![forbid(unsafe_code)]

use std::io::{Read, Write, stdin, stdout};
use std::path::{Path, PathBuf};
use std::process::abort;
use std::thread::sleep;
use std::time::Duration;

use readaloud_helper::engine::{Ended, Engine, EngineError, Heard, Voice};
use readaloud_helper::protocol::{self, Card, CardKind, EngineKind, Failure, PROTOCOL, Tell};
use readaloud_helper::serve::{TO_NOBODY, serve};

/// Half a second of sound for every word, in stretches of a tenth, as loud as the voice's
/// recording, and quieter with every take. It has
/// no other sense of time: without a word about it, all of that is there at once.
///
/// Two sentences it can really say, in any order and as often as they are asked for: those of the samples that
/// come with the app. So words can be looked for in them. Every text that it is asked for, but for what is said to
/// nobody, is a line in `said.txt` beside the voice files.
struct Hum {
    wrong: String,
    voices: PathBuf,
    readings: u32,
}

const RATE: u32 = 24_000;
const HELLO: &str = "Hello, I'm George.";
/// As it is written out for an engine that would say "red".
const THIS: &str = "This is how I sound when I reed to you.";

/// The two sentences by themselves: the sample has them with a silence between them.
fn spoken() -> Option<(Vec<f32>, Vec<f32>)> {
    let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/samples/bm_george.wav");
    let samples = readaloud_core::wav::read(Path::new(sample)).ok()?.samples;
    // The longest silence in it.
    let (mut best, mut begun) = (0..0, None);
    for (at, sample) in samples.iter().enumerate() {
        match begun {
            _ if sample.abs() >= 0.005 => begun = None,
            None => begun = Some(at),
            Some(from) if at - from > best.len() && from > RATE as usize / 2 => best = from..at,
            Some(_) => {}
        }
    }
    let (hello, this) = samples.split_at(best.start.midpoint(best.end));
    Some((hello.to_vec(), this.to_vec()))
}

/// The sound of a text that is made of nothing but these two.
fn really_said(text: &str) -> Option<Vec<f32>> {
    let mut rest = text.trim();
    if !rest.starts_with(HELLO) && !rest.starts_with(THIS) {
        return None;
    }
    let (hello, this) = spoken()?;
    let mut sound = Vec::new();
    while !rest.is_empty() {
        let (one, after) = match (rest.strip_prefix(HELLO), rest.strip_prefix(THIS)) {
            (Some(after), _) => (&hello, after),
            (_, Some(after)) => (&this, after),
            _ => return None,
        };
        sound.extend(one);
        rest = after.trim_start();
    }
    Some(sound)
}

/// Whoever has the card, by the number of its process: for a card on which there is room for one only.
const ON_THE_CARD: &str = "on-the-card";

impl Hum {
    /// Only once, however often it is started.
    fn first_time(&self) -> bool {
        std::fs::File::create_new(self.voices.join("been-here")).is_ok()
    }
}

impl Engine for Hum {
    fn cards(&mut self) -> Result<Vec<Card>, EngineError> {
        let kind = CardKind::Separate;
        let me = std::process::id().to_string();
        let free_mb = match self.wrong.as_str() {
            "no-card" => return Ok(Vec::new()),
            "busy-card" => Some(100),
            // Another one that has it is another process, and so it is with the folders of two sets.
            "room-for-one" => {
                let other = self.voices.join("..").join(ON_THE_CARD);
                Some(if std::fs::read_to_string(other).is_ok_and(|who| who != me) { 100 } else { 8000 })
            }
            _ => None,
        };
        Ok(vec![Card { number: 3, name: "A Card".into(), kind, memory_mb: Some(8192), free_mb }])
    }

    fn open(&mut self, _: EngineKind, _: &Path, _: Option<u32>) -> Result<(), EngineError> {
        if self.wrong == "slow" {
            sleep(Duration::from_millis(400));
        }
        if self.wrong == "room-for-one" {
            let card = self.voices.join("..").join(ON_THE_CARD);
            std::fs::write(card, std::process::id().to_string()).unwrap_or(());
        }
        Ok(())
    }

    fn speak(
        &mut self,
        voice: &Voice,
        text: &str,
        take: u32,
        heard: &mut Heard,
    ) -> Result<Ended, EngineError> {
        let loud = match voice {
            Voice::Recorded { recording, .. } => recording[0],
            Voice::BuiltIn(_) => 0.75,
        } / (take + 1) as f32;
        self.readings += 1;
        // The first one is said to nobody.
        let in_earnest = self.readings > 1;
        if text != TO_NOBODY {
            let said = std::fs::File::options().create(true).append(true).open(self.voices.join("said.txt"));
            said.and_then(|mut said| writeln!(said, "{take} {text}")).unwrap_or(());
        }
        if self.wrong == "always-dies" && in_earnest {
            abort();
        }
        if let Some(mut sound) = really_said(text) {
            // The middle of the second sentence is not said, in the first take, or in none.
            let skips = self.wrong == "always-skips" || (self.wrong == "skips" && take == 0);
            if skips && let Some((hello, _)) = spoken().filter(|_| text.starts_with(HELLO)) {
                sound.drain(hello.len() + RATE as usize..hello.len() + 2 * RATE as usize);
            }
            for (n, stretch) in sound.chunks(RATE as usize / 10).enumerate() {
                match self.wrong.as_str() {
                    // In the middle of a sentence, and only once.
                    "dies" if n == 12 && self.first_time() => abort(),
                    // A tenth of a second in a fiftieth.
                    "takes-its-time" => sleep(Duration::from_millis(20)),
                    // It is held after 2.4 seconds until the test lets it go on.
                    "held" if n >= 24 => {
                        for _ in 0..1000 {
                            if self.voices.join("go-on").exists() || !heard(&[], RATE) {
                                break;
                            }
                            sleep(Duration::from_millis(10));
                        }
                    }
                    _ => {}
                }
                if !heard(stretch, RATE) {
                    return Ok(Ended::BrokenOff);
                }
            }
            return Ok(Ended::Said);
        }
        for (n, word) in text.split_whitespace().enumerate() {
            match self.wrong.as_str() {
                "slow" => sleep(Duration::from_millis(100)),
                "dies" if in_earnest && n == 2 && self.first_time() => {
                    eprintln!("a line before\na line before\nthe card has no more memory");
                    abort();
                }
                "falls-silent" if in_earnest && n == 2 => sleep(Duration::from_secs(3600)),
                "talks-nonsense" if in_earnest && n == 2 => {
                    stdout().write_all(b"The driver says hello.\n").unwrap_or(());
                }
                "prints" => (0..2000).for_each(|line| eprintln!("line {line} of a talkative driver")),
                _ => {}
            }
            if word.starts_with("unspeakable") {
                return Err(EngineError::new(Failure::Engine, "it cannot be said"));
            }
            let stretch = [loud; RATE as usize / 10];
            for _ in 0..5 {
                let goes_on = heard(&stretch, RATE);
                if !goes_on && self.wrong != "deaf" {
                    return Ok(Ended::BrokenOff);
                }
                if word == "slowly" || (in_earnest && self.wrong == "deaf") {
                    sleep(Duration::from_millis(if goes_on { 20 } else { 3_600_000 }));
                }
            }
        }
        Ok(Ended::Said)
    }
}

fn main() {
    let words: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [_, library, _, voices] = words.as_slice() else { abort() };
    let wrong = library.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match wrong.as_str() {
        // For half a minute, so that a test which fails leaves nothing behind for good.
        "never-greets" => (0..3000).for_each(|_| {
            // For somebody to see that it is still there.
            std::fs::write(voices.join("alive"), "").unwrap_or(());
            sleep(Duration::from_millis(10));
        }),
        "ends-at-once" => {
            eprintln!("libvulkan is not what it was");
            for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GGML_")) {
                eprintln!("{name} is set");
            }
            std::process::exit(7);
        }
        "is-older" => {
            let hello = Tell::Hello { protocol: PROTOCOL + 1, version: "0.0.1".into(), engine: None };
            protocol::write(&mut stdout(), &hello).unwrap_or(());
            stdin().read_to_end(&mut Vec::new()).unwrap_or(0);
        }
        "is-another-program" => println!("Usage: something else entirely"),
        _ => {
            let hum = Hum { wrong, voices: voices.clone(), readings: 0 };
            let card = voices.join("..").join(ON_THE_CARD);
            let served = serve(stdin(), stdout(), Some("a hum"), Some(Ok(Box::new(hum))), voices, |_| {
                if std::fs::read_to_string(&card).is_ok_and(|who| who == std::process::id().to_string()) {
                    std::fs::remove_file(&card).unwrap_or(());
                }
                std::process::exit(0);
            });
            std::process::exit(i32::from(served.is_err()));
        }
    }
}
