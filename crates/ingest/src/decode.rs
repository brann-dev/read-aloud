//! Bytes to text, whatever they were written in.

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

/// The text in `bytes`, or `None` when they are not text.
///
/// A byte order mark is believed first; then the bytes themselves, since text that is valid
/// UTF-8 and has letters beyond ASCII is never anything else by chance, whatever it says it
/// is; then `declared`, what the file or the server says; then Windows-1252, which is what
/// old files in Western languages are in.
pub fn text(bytes: &[u8], declared: Option<&str>) -> Option<String> {
    let encoding = if let Some((marked, _)) = Encoding::for_bom(bytes) {
        marked
    } else if let Some(wide) = utf16_without_mark(bytes) {
        wide
    } else if bytes.contains(&0) || is_mostly_control(bytes) {
        return None;
    } else if std::str::from_utf8(bytes).is_ok() {
        UTF_8
    } else {
        declared
            .and_then(|label| Encoding::for_label(label.trim().as_bytes()))
            .filter(|encoding| *encoding != UTF_8)
            .unwrap_or(WINDOWS_1252)
    };
    // `decode` takes the mark off again.
    Some(encoding.decode(bytes).0.into_owned())
}

/// The encoding an XML file or an HTML page states about itself near its start.
pub fn declared(bytes: &[u8]) -> Option<String> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_lowercase();
    let from_xml = start.trim_start().strip_prefix("<?xml").and_then(|rest| {
        let declaration = rest.split("?>").next()?;
        value_after(declaration, "encoding")
    });
    from_xml.or_else(|| {
        start
            .match_indices("<meta")
            .find_map(|(at, _)| value_after(start[at..].split('>').next()?, "charset"))
    })
}

/// The value in `name = "value"` or `name=value`.
pub fn value_after(text: &str, name: &str) -> Option<String> {
    let rest = text[text.find(name)? + name.len()..].trim_start().strip_prefix('=')?;
    let value: String = rest
        .trim_start_matches([' ', '"', '\''])
        .chars()
        .take_while(|sign| sign.is_ascii_alphanumeric() || matches!(sign, '-' | '_' | ':' | '.'))
        .collect();
    (!value.is_empty()).then_some(value)
}

/// UTF-16 whose file has no mark: in Western text every other byte is zero.
fn utf16_without_mark(bytes: &[u8]) -> Option<&'static Encoding> {
    let start = &bytes[..bytes.len().min(1024) & !1];
    if start.len() < 8 {
        return None;
    }
    let zeros = |from: usize| start.iter().skip(from).step_by(2).filter(|byte| **byte == 0).count();
    let (first, second, half) = (zeros(0), zeros(1), start.len() / 2);
    if second * 10 > half * 8 && first == 0 {
        Some(UTF_16LE)
    } else if first * 10 > half * 8 && second == 0 {
        Some(UTF_16BE)
    } else {
        None
    }
}

/// True for a program, a picture or a packed file: control characters are everywhere.
fn is_mostly_control(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(8192)];
    let control = start.iter().filter(|byte| **byte < 0x20 && !matches!(**byte, 9..=13 | 0x1b)).count();
    control * 50 > start.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_is_read_with_and_without_its_mark() {
        assert_eq!(text("caf\u{e9}".as_bytes(), None).as_deref(), Some("caf\u{e9}"));
        assert_eq!(text(b"\xef\xbb\xbfcaf\xc3\xa9", None).as_deref(), Some("caf\u{e9}"));
        assert_eq!(
            text("caf\u{e9}".as_bytes(), Some("iso-8859-1")).as_deref(),
            Some("caf\u{e9}"),
            "a wrong label"
        );
    }

    #[test]
    fn utf16_is_read_with_and_without_its_mark() {
        let wide: Vec<u8> = "Hello there".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(text(&wide, None).as_deref(), Some("Hello there"));
        let marked: Vec<u8> = "\u{feff}caf\u{e9}".encode_utf16().flat_map(u16::to_be_bytes).collect();
        assert_eq!(text(&marked, None).as_deref(), Some("caf\u{e9}"));
    }

    #[test]
    fn old_files_are_read_as_windows_1252_unless_they_say_otherwise() {
        assert_eq!(text(b"\x93caf\xe9\x94", None).as_deref(), Some("\u{201c}caf\u{e9}\u{201d}"));
        assert_eq!(
            text(b"\xcf\xf0\xe8\xe2\xe5\xf2", Some("windows-1251")).as_deref(),
            Some("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}")
        );
        assert_eq!(text(b"caf\xe9", Some("no such thing")).as_deref(), Some("caf\u{e9}"));
    }

    #[test]
    fn a_program_or_a_picture_is_not_text() {
        assert_eq!(text(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0", None), None);
        assert_eq!(text(&[1, 2, 3, 4, 5, 6, 7, 0x80, 0x81], None), None);
    }

    #[test]
    fn the_encoding_a_document_states_is_found() {
        assert_eq!(
            declared(b"<?xml version=\"1.0\" encoding='ISO-8859-1'?><p/>").as_deref(),
            Some("iso-8859-1")
        );
        assert_eq!(declared(b"<html><head><META CHARSET=\"Shift_JIS\">").as_deref(), Some("shift_jis"));
        assert_eq!(
            declared(b"<meta http-equiv=Content-Type content=\"text/html; charset=windows-1251\">")
                .as_deref(),
            Some("windows-1251")
        );
        assert_eq!(declared(b"<p>charset=nothing</p>"), None);
    }
}
