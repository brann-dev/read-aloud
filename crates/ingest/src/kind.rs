//! What kind of file something is: its content says first, its name second.

use percent_encoding::percent_decode_str;

use crate::archive::Archive;
use crate::fetch::Answer;
use crate::limits::TEXT_BYTES;
use crate::{IngestError, clean, decode};

/// A file, opened as far as telling its kind needed.
#[derive(Debug)]
pub enum Format {
    /// Its bytes are where they were.
    Pdf,
    Epub(Box<Archive>),
    Word(Box<Archive>),
    Html(String),
    Markdown(String),
    Text(String),
}

/// Tells the kind of a file. `bytes` are taken when the file is an archive.
pub fn of(bytes: &mut Vec<u8>, name: &str) -> Result<Format, IngestError> {
    let start = &bytes[..bytes.len().min(1024)];
    // The mark of a PDF may come after some bytes of something else.
    if start.windows(5).any(|window| window == b"%PDF-") {
        return Ok(Format::Pdf);
    }
    if start.starts_with(b"PK\x03\x04") || start.starts_with(b"PK\x05\x06") {
        return archive(std::mem::take(bytes));
    }
    if is_locked_office(start, bytes) {
        return Err(IngestError::Password("an Office file".to_string()));
    }
    if let Some(what) = known_and_not_read(start) {
        return Err(IngestError::Unsupported(what.to_string()));
    }
    if bytes.len() > TEXT_BYTES {
        return Err(IngestError::TooLarge(format!("a text of {} bytes", bytes.len())));
    }
    let extension = extension(name);
    let Some(text) = decode::text(bytes, decode::declared(bytes).as_deref()) else {
        let start: String = bytes.iter().take(8).map(|byte| format!("{byte:02x}")).collect();
        return Err(IngestError::Unsupported(format!("not text; named .{extension}, begins with {start}")));
    };
    if is_html(&text) || matches!(extension.as_str(), "html" | "htm" | "xhtml") {
        return Ok(Format::Html(text));
    }
    if text.trim_start().starts_with("<?xml") {
        return Err(IngestError::Unsupported("an XML file that is not a page".to_string()));
    }
    Ok(match extension.as_str() {
        "md" | "markdown" | "mdown" | "mkd" | "mkdn" | "mdx" => Format::Markdown(text),
        _ => Format::Text(text),
    })
}

fn archive(bytes: Vec<u8>) -> Result<Format, IngestError> {
    let mut archive = Archive::open(bytes)?;
    if archive.has("META-INF/container.xml") {
        return Ok(Format::Epub(Box::new(archive)));
    }
    if archive.has("[Content_Types].xml") {
        let types = archive.text("[Content_Types].xml")?.unwrap_or_default();
        if types.contains("wordprocessingml.") || types.contains("ms-word.") {
            return Ok(Format::Word(Box::new(archive)));
        }
        return Err(IngestError::Unsupported("an Office file that is not a Word document".to_string()));
    }
    Err(IngestError::Unsupported("a ZIP archive that is neither an e-book nor a Word document".to_string()))
}

/// What Office files began with before they were archives.
const OLD_OFFICE: &[u8] = b"\xd0\xcf\x11\xe0";

/// A password turns a .docx into a file of the old kind with the new one inside.
fn is_locked_office(start: &[u8], bytes: &[u8]) -> bool {
    let locked: Vec<u8> = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let within = &bytes[..bytes.len().min(1 << 20)];
    start.starts_with(OLD_OFFICE) && within.windows(locked.len()).any(|window| window == locked)
}

/// Files that are easily taken for ones that are read, named for a report.
fn known_and_not_read(start: &[u8]) -> Option<&'static str> {
    if start.starts_with(OLD_OFFICE) {
        return Some("an old Office file (.doc)");
    }
    if start.get(60..68).is_some_and(|kind| kind == b"BOOKMOBI") || start.starts_with(b"TPZ") {
        return Some("a Kindle book");
    }
    start.starts_with(b"{\\rtf").then_some("a Rich Text file (.rtf)")
}

/// The page in an answer from a server, or `None` when the answer is a file.
pub fn of_answer(answer: &Answer) -> Option<String> {
    let start = &answer.body[..answer.body.len().min(1024)];
    if start.starts_with(b"PK\x03\x04") || start.windows(5).any(|window| window == b"%PDF-") {
        return None;
    }
    let kind = answer.content_type.to_ascii_lowercase();
    let declared = decode::value_after(&kind, "charset").or_else(|| decode::declared(&answer.body));
    let text = decode::text(&answer.body, declared.as_deref())?;
    (kind.contains("html") || is_html(&text)).then_some(text)
}

fn is_html(text: &str) -> bool {
    let start: String = text.trim_start().chars().take(2048).collect::<String>().to_ascii_lowercase();
    ["<!doctype html", "<html", "<head", "<body"].iter().any(|sign| start.starts_with(sign))
        || ((start.starts_with("<?xml") || start.starts_with("<!--")) && start.contains("<html"))
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase()).unwrap_or_default()
}

/// A title from a file's name: without its folder and extension, `_` as spaces.
pub fn title_from(name: &str) -> String {
    let name = percent_decode_str(name).decode_utf8_lossy();
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.len() <= 8 && !extension.contains(' ') => {
            stem
        }
        _ => name,
    };
    clean::tidy(&stem.replace('_', " "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(bytes: &[u8], name: &str) -> Result<Format, IngestError> {
        of(&mut bytes.to_vec(), name)
    }

    #[test]
    fn the_content_says_more_than_the_name() {
        assert!(matches!(kind(b"%PDF-1.7 ...", "book.txt"), Ok(Format::Pdf)));
        assert!(matches!(kind(b"<!DOCTYPE html><p>One", "page.txt"), Ok(Format::Html(_))));
        assert!(matches!(kind(b"<?xml version=\"1.0\"?>\n<html xmlns=\"x\">", ""), Ok(Format::Html(_))));
    }

    #[test]
    fn the_name_tells_markdown_from_text() {
        assert!(matches!(kind(b"# One", "notes.MD"), Ok(Format::Markdown(_))));
        assert!(matches!(kind(b"# One", "notes.txt"), Ok(Format::Text(_))));
        assert!(matches!(kind(b"One", ""), Ok(Format::Text(_))));
    }

    #[test]
    fn a_kind_that_is_not_read_is_named() {
        let mut kindle = vec![b'x'; 60];
        kindle.extend(b"BOOKMOBI");
        for (bytes, name, named) in [
            (&b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"[..], "a.doc", "old Office"),
            (&kindle[..], "a.azw3", "Kindle"),
            (b"{\\rtf1 Hello}", "a.rtf", "Rich Text"),
            (b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR", "a.png", "named .png"),
            (b"<?xml version=\"1.0\"?><svg/>", "a.svg", "XML"),
        ] {
            match kind(bytes, name) {
                Err(IngestError::Unsupported(detail)) => assert!(detail.contains(named), "{detail}"),
                other => panic!("expected Unsupported for {name}, got {other:?}"),
            }
        }
    }

    #[test]
    fn an_office_file_with_a_password_is_told_from_an_old_one() {
        let mut locked = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec();
        locked.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
        let read = kind(&locked, "a.docx");
        assert!(matches!(read, Err(IngestError::Password(_))), "{read:?}");
    }

    #[test]
    fn a_title_is_made_from_a_file_name() {
        assert_eq!(title_from("The_Lighthouse.keeper.txt"), "The Lighthouse.keeper");
        assert_eq!(title_from("C:\\Users\\a\\Notes 2.md"), "Notes 2");
        assert_eq!(title_from("a%20paper.pdf"), "a paper");
        assert_eq!(title_from("Mr. Smith"), "Mr. Smith");
        assert_eq!(title_from(""), "");
    }
}
