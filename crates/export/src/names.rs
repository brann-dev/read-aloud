//! Names for files and folders that every system takes, made from titles that say anything.

use std::borrow::Cow;

/// How a document without a title is called.
pub const UNTITLED: &str = "Untitled";

/// The most bytes that a title gives to a name. Linux takes 255 for a name and Windows' own
/// programs 260 letters for a whole path, in which this is there twice: the folder and the
/// chapter. The tags have the title in full.
const LONGEST: usize = 80;

/// What Windows does not allow in a name. It includes what separates folders anywhere.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// The name of the only file of a document, without its ending, or of its folder.
pub fn of_document(title: &str) -> String {
    let name = safe(title).unwrap_or_else(|| UNTITLED.to_string());
    // A device to Windows, whatever comes after the first dot.
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    if is_device(&stem) { format!("_{name}") } else { name }
}

/// The name of one of several chapters, without its ending. `number` counts from 1. The number
/// in front puts the files in order everywhere, and keeps the name from being a device's.
pub fn of_chapter(number: usize, count: usize, title: Option<&str>) -> String {
    let digits = count.to_string().len().max(2);
    let name = title.and_then(safe).unwrap_or_else(|| chapter(number));
    format!("{number:0digits$} {name}")
}

/// What a chapter without a title is called.
pub fn chapter(number: usize) -> String {
    format!("Chapter {number}")
}

/// `None` when nothing is left of the title.
fn safe(title: &str) -> Option<String> {
    let seen: String = title
        .chars()
        .filter(|letter| !is_unseen(*letter))
        .map(|letter| if letter.is_control() || FORBIDDEN.contains(&letter) { ' ' } else { letter })
        .collect();
    let words = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    // A dot in front hides a file, and Windows drops dots and spaces at the end. Without them
    // there is no `..` either.
    let edges: &[char] = &['.', ' '];
    // The app ends a title that it made from a text's first words with "…": `words….mp3`.
    let end: &[char] = &['.', ' ', '…'];
    let name = shortened(words.trim_matches(edges).trim_end_matches(end)).trim_end_matches(end);
    (!name.is_empty()).then(|| name.to_string())
}

/// Marks that turn the direction of writing or have no width. In a name they can only mislead:
/// one of them makes `gpj.exe` look like `exe.jpg`. The one that joins emoji is not among them.
fn is_unseen(letter: char) -> bool {
    matches!(letter,
        '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// Cut to `LONGEST`, between two words where that does not cost half of it.
fn shortened(name: &str) -> &str {
    if name.len() <= LONGEST {
        return name;
    }
    let cut = &name[..name.floor_char_boundary(LONGEST)];
    // The next letter tells whether the cut is at the end of a word already.
    if name[cut.len()..].starts_with(' ') {
        return cut;
    }
    match cut.rfind(' ') {
        Some(space) if space >= LONGEST / 2 => &cut[..space],
        _ => cut,
    }
}

fn is_device(stem: &str) -> bool {
    let numbered = |name: &str| {
        name.strip_prefix("COM").or_else(|| name.strip_prefix("LPT")).is_some_and(|number| {
            let mut letters = number.chars();
            matches!((letters.next(), letters.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
        })
    };
    matches!(stem, "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered(stem)
}

/// A title as a line of a tag: in one line, without what cannot be seen, and of a length that
/// a small player bears.
pub fn line(title: &str) -> Cow<'_, str> {
    const LETTERS: usize = 250;
    let odd = |letter: char| letter.is_control() || is_unseen(letter);
    if title.chars().count() <= LETTERS && !title.contains(odd) && title.trim() == title {
        return Cow::Borrowed(title);
    }
    let seen: String = title
        .chars()
        .filter(|letter| !is_unseen(*letter))
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .collect();
    let words = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    Cow::Owned(words.chars().take(LETTERS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_title_stays_as_it_is() {
        for title in
            ["Moby-Dick", "Les Misérables", "Was tun, wenn's brennt", "東京物語", "R.U.R", "👩‍🚀 & Co."]
        {
            assert_eq!(of_document(title), title.trim_end_matches('.'));
        }
    }

    #[test]
    fn the_dots_that_end_a_title_made_from_the_first_words_stay_out_of_the_name() {
        assert_eq!(of_document("It was the habit of the old judge…"), "It was the habit of the old judge");
        assert_eq!(of_document("Wait… what?"), "Wait… what");
        assert_eq!(of_document("And then. …"), "And then");
    }

    #[test]
    fn what_a_system_does_not_allow_becomes_a_space() {
        assert_eq!(of_document("AC/DC: Who *is* \"it\"?"), "AC DC Who is it");
        assert_eq!(of_document("One\r\nTwo\tThree\u{0}Four"), "One Two Three Four");
        assert_eq!(of_document("C:\\Windows\\System32"), "C Windows System32");
        assert_eq!(of_document("annual\u{202e}gpj.exe"), "annualgpj.exe");
    }

    #[test]
    fn no_title_leads_out_of_the_folder_or_hides_the_file() {
        for (title, name) in [
            ("..", UNTITLED),
            (".", UNTITLED),
            ("../../etc/passwd", "etc passwd"),
            ("/", UNTITLED),
            (".bashrc", "bashrc"),
            ("... and then?", "and then"),
            ("Wait...", "Wait"),
            ("The end. ", "The end"),
        ] {
            assert_eq!(of_document(title), name, "{title:?}");
        }
    }

    #[test]
    fn a_document_without_a_title_and_a_chapter_without_one_have_a_name() {
        for title in ["", "   ", "???", "\u{200b}"] {
            assert_eq!(of_document(title), UNTITLED);
            assert_eq!(of_chapter(3, 12, Some(title)), "03 Chapter 3");
        }
        assert_eq!(of_chapter(3, 12, None), "03 Chapter 3");
    }

    #[test]
    fn names_that_are_devices_on_windows_are_told_apart_from_them() {
        for title in ["CON", "con", "Nul", "aux.old", "COM1", "lpt9", "COM²", "nul .txt"] {
            assert_eq!(of_document(title), format!("_{title}"));
        }
        for title in ["Contact", "COM", "COM10", "Null", "Falcon", "The con"] {
            assert_eq!(of_document(title), title);
        }
        assert_eq!(of_chapter(1, 2, Some("CON")), "01 CON");
    }

    #[test]
    fn numbers_have_as_many_digits_as_the_last_one_and_two_at_least() {
        assert_eq!(of_chapter(1, 2, Some("Loomings")), "01 Loomings");
        assert_eq!(of_chapter(7, 99, Some("Loomings")), "07 Loomings");
        assert_eq!(of_chapter(7, 135, Some("Loomings")), "007 Loomings");
    }

    #[test]
    fn a_long_title_is_cut_between_words_and_never_inside_a_letter() {
        let words = of_document(&"never ending ".repeat(40));
        assert!(words.len() <= LONGEST && words.ends_with("ending"), "{words}");
        assert_eq!(of_document(&"a".repeat(300)).len(), LONGEST);
        assert_eq!(of_document(&"é".repeat(300)).chars().count(), LONGEST / 2);
        assert_eq!(of_document(&"🚀".repeat(300)).chars().count(), LONGEST / 4);
        let whole = format!("{} {}", "a".repeat(LONGEST), "b");
        assert_eq!(of_document(&whole).len(), LONGEST, "a word that just fits is not lost");
    }

    #[test]
    fn a_line_of_a_tag_keeps_what_a_name_may_not_have() {
        assert_eq!(line("AC/DC: Who?"), "AC/DC: Who?");
        assert_eq!(line(" One\nTwo\u{0} "), "One Two");
        assert_eq!(line(&"é".repeat(1000)).chars().count(), 250);
    }
}
