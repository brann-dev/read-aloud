//! Speech whose every sound has a known time, for teaching and measuring `crates/word-times`.
//!
//!     cargo run --release -p readaloud-core --example timed_sounds -- MODELS ONNXRUNTIME LIST OUT
//!
//! LIST has a line `VOICE<tab>SPEED<tab>SENTENCE` for each. OUT is a folder: `N.f32` gets the
//! samples (24 kHz, 32-bit floats), and `sounds.jsonl` a line for each with its sounds and words.

use std::io::Write;
use std::path::Path;

use readaloud_core::levels::sensible_threads;
use readaloud_core::models::{KOKORO_FOLDER, KOKORO_MODEL};
use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::Speed;
use readaloud_core::speech::kokoro::{Fallbacks, Kokoro, KokoroFiles};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [models, library, list, out] = &arguments[..] else {
        return Err("usage: timed_sounds MODELS ONNXRUNTIME LIST OUT".into());
    };
    let folder = Path::new(models).join(KOKORO_FOLDER);
    let files = KokoroFiles { model: folder.join(KOKORO_MODEL), voices: folder.join("voices") };
    let runtime = OnnxRuntime::load(Path::new(library))?;
    let kokoro = Kokoro::load(&files, runtime, Fallbacks::guessing()?, sensible_threads())?;
    let out = Path::new(out);
    std::fs::create_dir_all(out)?;
    let mut told = std::io::BufWriter::new(std::fs::File::create(out.join("sounds.jsonl"))?);
    for (row, line) in std::fs::read_to_string(list)?.lines().enumerate() {
        let mut parts = line.splitn(3, '\t');
        let (Some(voice), Some(speed), Some(text)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("line {} of the list has not three parts", row + 1).into());
        };
        let said = match kokoro.speak_with_sounds(text, voice, Speed::try_from(speed.parse::<f64>()?)?) {
            Ok(said) => said,
            Err(error) => {
                eprintln!("line {} is left out: {error}", row + 1);
                continue;
            }
        };
        let bytes: Vec<u8> = said.utterance.samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        std::fs::write(out.join(format!("{row}.f32")), bytes)?;
        let sounds: Vec<_> = said.sounds.iter().map(|(sound, (start, end))| (sound, start, end)).collect();
        let words: Vec<_> = said.words.iter().map(|(at, of)| (at.start, at.end, of.start, of.end)).collect();
        let about = serde_json::json!({
            "row": row, "voice": voice, "speed": speed, "text": text, "sounds": sounds, "words": words,
        });
        writeln!(told, "{about}")?;
    }
    Ok(())
}
