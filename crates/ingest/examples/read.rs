//! Prints what would be read aloud of a file or a link:
//! `cargo run -p readaloud-ingest --example read -- FILE_OR_LINK`.

use std::path::Path;
use std::process::ExitCode;

use readaloud_ingest::{Block, Reach, from_link, from_path};

fn main() -> ExitCode {
    let Some(what) = std::env::args().nth(1) else {
        eprintln!("usage: read FILE_OR_LINK");
        return ExitCode::FAILURE;
    };
    let is_link = what.starts_with("http://") || what.starts_with("https://");
    let read = if is_link { from_link(&what, Reach::Anywhere) } else { from_path(Path::new(&what)) };
    match read {
        Ok(document) => {
            println!("{:?}: {}", document.kind, document.title);
            println!(
                "author {:?}, language {:?}, site {:?}",
                document.author, document.language, document.site
            );
            for chapter in &document.chapters {
                println!("\n==== {}", chapter.title.as_deref().unwrap_or("(no title)"));
                for block in &chapter.blocks {
                    match block {
                        Block::Heading(text) => println!("\n## {text}"),
                        Block::Paragraph(text) => println!("\n{text}"),
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
