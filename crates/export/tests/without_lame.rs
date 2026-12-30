//! A build that leaves LAME out: `cargo test -p readaloud-export --no-default-features`.
#![cfg(not(feature = "lame"))]

use std::convert::Infallible;

use readaloud_export::{Chapter, Document, Export, ExportError, Go, Reading};

#[test]
fn it_says_that_it_cannot_write_mp3_and_leaves_nothing() {
    let folder = std::env::temp_dir().join(format!("readaloud-export-{}-without", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let chapter = |text: &str| Chapter { title: None, text: text.to_string(), manner: String::new() };
    let document =
        Document { title: "A".to_string(), author: None, chapters: vec![chapter("One."), chapter("Two.")] };
    let reading =
        Reading { engine: "kokoro".to_string(), voice: "af_heart".to_string(), speed: "1".to_string() };
    let speak = |_| [Ok::<_, Infallible>(vec![0.0; 100])];
    let refused = Export::prepare(&document, &reading, &folder).unwrap().run(speak, &mut |_| Go::On);
    let left = std::fs::read_dir(&folder).unwrap().count();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(matches!(refused, Err(ExportError::NoMp3)), "{refused:?}");
    assert_eq!(left, 0);
}
