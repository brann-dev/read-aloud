//! Writes a recording that `readaloud speak --out` made as an MP3, and says how fast that was
//! and how large it is: `cargo run --release -p readaloud-export --example encode -- WAV FOLDER`.

use std::convert::Infallible;
use std::path::Path;
use std::time::Instant;

use readaloud_export::{Chapter, Document, Export, Go, Reading, SAMPLE_RATE};

/// The WAV files of `readaloud` have a header of this length, and 16-bit samples after it.
const HEADER: usize = 44;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let (Some(wav), Some(folder)) = (arguments.next(), arguments.next()) else {
        return Err("two arguments are needed: a WAV file and a folder that exists".into());
    };
    let bytes = std::fs::read(&wav)?;
    let samples: Vec<f32> = bytes
        .get(HEADER..)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|two| f32::from(i16::from_le_bytes(*two)) / 32_767.0)
        .collect();

    let title = Path::new(&wav).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let document = Document {
        title,
        author: None,
        chapters: vec![Chapter { title: None, text: wav, manner: String::new() }],
    };
    let reading = Reading { engine: "a file".into(), voice: "its own".into(), speed: "1".into() };
    // About as long as the sentences that the speech comes in.
    let speak = |_| samples.chunks(5 * SAMPLE_RATE as usize).map(|piece| Ok::<_, Infallible>(piece.to_vec()));
    let began = Instant::now();
    let finished = Export::prepare(&document, &reading, Path::new(&folder))?.run(speak, &mut |_| Go::On)?;
    let took = began.elapsed().as_secs_f64();

    let seconds = finished.audio.as_secs_f64();
    let size = std::fs::metadata(&finished.path)?.len() as f64;
    println!("{}", finished.path.display());
    println!("{seconds:.1} s of sound in {took:.2} s: {:.0} times as fast as it plays", seconds / took);
    println!("{:.1} MB an hour", size / seconds * 3600.0 / 1e6);
    Ok(())
}
