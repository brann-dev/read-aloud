//! The sounds of the words of each line, as JSON: for measuring `crates/word-times` on speech that is
//! there already.
//!
//!     cargo run --release -p readaloud-core --example sounds_of -- FILE [--british]

use readaloud_core::speech::Accent;
use readaloud_core::speech::kokoro::{Fallbacks, Sounds};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let file = arguments.first().ok_or("usage: sounds_of FILE [--british]")?;
    let accent =
        if arguments.iter().any(|it| it == "--british") { Accent::British } else { Accent::American };
    let sounds = Sounds::new(Fallbacks::guessing()?)?;
    for text in std::fs::read_to_string(file)?.lines().filter(|line| !line.trim().is_empty()) {
        let words: Vec<_> = sounds
            .of(text, accent, &[])?
            .into_iter()
            .map(|(at, said)| (text[at].to_string(), said))
            .collect();
        println!("{}", serde_json::json!({ "text": text, "words": words }));
    }
    Ok(())
}
