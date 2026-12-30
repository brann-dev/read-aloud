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
use readaloud_helper::serve::serve;

/// Half a second of sound for every word, in stretches of a tenth, as loud as the voice's
/// recording, and quieter with every take. It has
/// no other sense of time: without a word about it, all of that is there at once.
struct Hum {
    wrong: String,
    voices: PathBuf,
    readings: u32,
}

const RATE: u32 = 24_000;

impl Hum {
    /// Only once, however often it is started.
    fn first_time(&self) -> bool {
        std::fs::File::create_new(self.voices.join("been-here")).is_ok()
    }
}

impl Engine for Hum {
    fn cards(&mut self) -> Result<Vec<Card>, EngineError> {
        let kind = CardKind::Separate;
        Ok(vec![Card { number: 3, name: "A Card".into(), kind, memory_mb: Some(8192), free_mb: None }])
    }

    fn open(&mut self, _: EngineKind, _: &Path, _: Option<u32>) -> Result<(), EngineError> {
        if self.wrong == "slow" {
            sleep(Duration::from_millis(400));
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
            let served = serve(stdin(), stdout(), Some("a hum"), Some(Ok(Box::new(hum))), voices, |_| {
                std::process::exit(0);
            });
            std::process::exit(i32::from(served.is_err()));
        }
    }
}
