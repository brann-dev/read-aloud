//! Documents made by the tests, so that where they come from is plain.
//!
//! Each file of tests is a program of its own and uses only some of this.
#![allow(dead_code)]

pub mod paper;

use std::io::{Cursor, Write};

use readaloud_ingest::{Block, Document};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// An archive of these entries, in this order.
pub fn zipped(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        // The first entry of an e-book names its kind and is not packed.
        let method =
            if *name == "mimetype" { CompressionMethod::Stored } else { CompressionMethod::Deflated };
        writer
            .start_file(*name, SimpleFileOptions::default().compression_method(method))
            .expect("a new entry");
        writer.write_all(content.as_bytes()).expect("in memory");
    }
    writer.finish().expect("in memory").into_inner()
}

/// The titles of the chapters.
pub fn titles(document: &Document) -> Vec<&str> {
    document.chapters.iter().map(|chapter| chapter.title.as_deref().unwrap_or("-")).collect()
}

/// Everything that would be read, a line for a block, headings with `#`.
pub fn script(document: &Document) -> Vec<String> {
    let blocks = document.chapters.iter().flat_map(|chapter| &chapter.blocks);
    blocks
        .map(|block| match block {
            Block::Heading(text) => format!("# {text}"),
            Block::Paragraph(text) => text.clone(),
        })
        .collect()
}
