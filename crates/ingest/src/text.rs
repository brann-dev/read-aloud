//! Plain text files.
//!
//! The one question is what a line end means. In a file wrapped at a fixed width it means
//! nothing; in a file with one paragraph to a line it ends the paragraph; and in a list or
//! a verse inside a wrapped file it was meant.

use crate::clean;
use crate::lines::Words;
use crate::outline::{Piece, without_empty_headings};

/// The paragraphs of a text. The one kind of heading that can be told for certain is
/// "Chapter" and a number, on lines of its own.
pub fn read(text: &str) -> Vec<Piece> {
    let text = without_illustrations(&clean::characters(text));
    let lines = without_gutenberg_licence(text.lines().collect());
    let words = Words::of(lines.iter().copied());
    let width = wrap_width(&lines);
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut previous: Option<&str> = None;
    for line in lines {
        if line.trim().is_empty() {
            finish(&mut current, &mut paragraphs);
            previous = None;
            continue;
        }
        if previous.is_some_and(|before| !goes_on(before, line, width)) {
            finish(&mut current, &mut paragraphs);
        }
        words.join(&mut current, line);
        previous = Some(line);
    }
    finish(&mut current, &mut paragraphs);
    // The lines of a table of contents look the same, and have nothing under them.
    if paragraphs.iter().any(|piece| matches!(piece, Piece::Heading { .. })) {
        paragraphs = without_empty_headings(paragraphs);
    }
    paragraphs
}

fn finish(current: &mut String, paragraphs: &mut Vec<Piece>) {
    let text = clean::tidy(&without_typed_marks(&std::mem::take(current)));
    if begins_a_chapter(&text) {
        paragraphs.push(Piece::Heading { level: 1, text });
    } else if clean::has_words(&text) {
        paragraphs.push(Piece::Paragraph(text));
    }
}

/// "CHAPTER IV.", "Chapter 12: The Lamp", "Chapter the First": short, and no sentence.
fn begins_a_chapter(text: &str) -> bool {
    let mut words = text.split_whitespace();
    if !words.next().is_some_and(|word| word.eq_ignore_ascii_case("chapter")) || text.chars().count() > 120 {
        return false;
    }
    let number = words
        .next()
        .map(|word| word.trim_end_matches(['.', ':', ',', '-', '\u{2014}', ']']))
        .unwrap_or_default();
    let is_number = !number.is_empty()
        && (number.bytes().all(|byte| byte.is_ascii_digit())
            || number.bytes().all(|byte| b"IVXLC".contains(&byte)));
    let spelled = [
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
        "thirty",
        "forty",
        "fifty",
        "the",
    ];
    let first = number.split('-').next().unwrap_or_default().to_lowercase();
    // "Chapter 3 is about the lamp." is a sentence about a chapter.
    (is_number || spelled.contains(&first.as_str()))
        && !words.next().is_some_and(|word| word.starts_with(char::is_lowercase))
}

/// The column the file is wrapped at, or `None` when its lines were not wrapped: then every
/// line end was meant. 95 lines of 100 are no longer than it.
fn wrap_width(lines: &[&str]) -> Option<usize> {
    let mut lengths: Vec<usize> =
        lines.iter().map(|line| line.trim_end().chars().count()).filter(|length| *length > 0).collect();
    lengths.sort_unstable();
    let width = *lengths.get(lengths.len() * 95 / 100)?;
    (45..=120).contains(&width).then_some(width)
}

/// True when the line end between two lines says nothing, so that they are one paragraph.
fn goes_on(before: &str, line: &str, width: Option<usize>) -> bool {
    let Some(width) = width else { return false };
    let indent = |text: &str| text.chars().take_while(|sign| sign.is_whitespace()).count();
    if starts_an_entry(line) || (indent(line) > indent(before) + 1 && !starts_an_entry(before)) {
        return false;
    }
    let first_word = line.split_whitespace().next().map_or(0, |word| word.chars().count());
    let with_next_word = before.trim_end().chars().count() + 1 + first_word;
    if with_next_word * 5 > width * 4 {
        return true;
    }
    // The next word would have fitted, so the line was ended on purpose: a verse, an
    // address, a title. One that stops in the middle of a sentence still goes on.
    before.trim_end().ends_with([',', ';', '-', '\u{2014}', '\u{2013}'])
        || line.trim_start().starts_with(char::is_lowercase)
}

/// True for a line that begins an entry of a list: a mark or a number, then a space.
fn starts_an_entry(line: &str) -> bool {
    let Some((mark, rest)) = line.trim_start().split_once(char::is_whitespace) else { return false };
    if rest.trim().is_empty() {
        return false;
    }
    let number = mark.strip_suffix(['.', ')']).is_some_and(|number| {
        (1..=3).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
    });
    number || matches!(mark, "-" | "*" | "+" | "\u{2022}" | "\u{2013}" | "\u{b7}" | "\u{25e6}" | "\u{25aa}")
}

/// Takes out the marks that stand for print in typed text: underscores for italics (`_so_`)
/// or a gap to fill in, but not those inside a name (`file_name`), and `M^{rs}` for raised
/// letters.
fn without_typed_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before = '\0';
    let mut signs = text.char_indices().peekable();
    // Where a raised part that has begun will end.
    let mut raised_until = None;
    while let Some((at, sign)) = signs.next() {
        let next = signs.peek().map(|(_, next)| *next);
        if sign == '^' && next == Some('{') {
            // Short, or it is something else that begins like one.
            raised_until = text[at..]
                .char_indices()
                .take(12)
                .find(|(_, sign)| *sign == '}')
                .map(|(length, _)| at + length);
            if raised_until.is_some() {
                signs.next();
                continue;
            }
        }
        let inside = before.is_alphanumeric() && next.is_some_and(char::is_alphanumeric);
        if raised_until == Some(at) {
            raised_until = None;
        } else if sign != '_' || inside {
            out.push(sign);
        }
        before = sign;
    }
    out
}

/// Typed books say where a picture was, `[Illustration]` or `[Illustration: and its caption]`,
/// the caption sometimes over many lines and with brackets of its own.
fn without_illustrations(text: &str) -> String {
    const MARK: &str = "[Illustration";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(MARK) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let mut depth = 0_usize;
        let end = rest.char_indices().take(2000).find_map(|(at, sign)| {
            depth = match sign {
                '[' => depth + 1,
                ']' => depth - 1,
                _ => depth,
            };
            (depth == 0).then_some(at + 1)
        });
        // One that is never closed is left as it is.
        let end = end.unwrap_or_else(|| {
            out.push_str(MARK);
            MARK.len()
        });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Project Gutenberg's files say where the book starts and ends; around it is the licence.
fn without_gutenberg_licence(mut lines: Vec<&str>) -> Vec<&str> {
    let mark = |line: &str, which: &str| {
        line.trim_start()
            .strip_prefix("***")
            .is_some_and(|rest| rest.trim_start().starts_with(which) && rest.contains("PROJECT GUTENBERG"))
    };
    if let Some(end) = lines.iter().rposition(|line| mark(line, "END OF")) {
        lines.truncate(end);
    }
    if let Some(start) = lines.iter().position(|line| mark(line, "START OF")) {
        lines.drain(..=start);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs(text: &str) -> Vec<String> {
        read(text).into_iter().map(Piece::into_text).collect()
    }

    const WRAPPED: &str = "\
The harbour board met on a Tuesday, as it always did, and for once every
chair was taken. Nobody had expected the lighthouse to come up, and yet it
was the only thing anybody wanted to talk about.

The keeper sat at the back and said nothing at all until the chair-
man asked him what he thought. The chairman wrote it down.
";

    #[test]
    fn a_text_wrapped_at_a_fixed_width_is_put_together_again() {
        assert_eq!(
            paragraphs(WRAPPED),
            [
                "The harbour board met on a Tuesday, as it always did, and for once every chair was taken. Nobody had expected the lighthouse to come up, and yet it was the only thing anybody wanted to talk about.",
                "The keeper sat at the back and said nothing at all until the chairman asked him what he thought. The chairman wrote it down.",
            ]
        );
    }

    #[test]
    fn a_text_with_one_paragraph_to_a_line_keeps_its_paragraphs() {
        let long = "A paragraph that goes on for a good while, because whoever wrote it used a word processor and never pressed Enter until the end of it.";
        let text = format!("{long}\n{long}\nShort one.\n{long}\n");
        assert_eq!(paragraphs(&text), [long, long, "Short one.", long]);
    }

    #[test]
    fn short_notes_keep_a_paragraph_to_a_line() {
        assert_eq!(
            paragraphs("Call mum\nBuy milk\nPick up the kids\n"),
            ["Call mum", "Buy milk", "Pick up the kids"]
        );
    }

    #[test]
    fn entries_of_a_list_stay_apart_and_their_own_lines_together() {
        let text = format!(
            "{WRAPPED}\n- the lamp, which is to be cleaned every morning before the sun is well\n  up\n- the log\n1. the stairs\n2. the door\n"
        );
        assert_eq!(
            paragraphs(&text)[2..],
            [
                "- the lamp, which is to be cleaned every morning before the sun is well up",
                "- the log",
                "1. the stairs",
                "2. the door"
            ]
        );
    }

    #[test]
    fn lines_ended_on_purpose_stay_apart_unless_the_sentence_goes_on() {
        let text = format!(
            "{WRAPPED}\nThe Board\nHarbour House\n\nThe sea was grey,\nThe sky was too,\nand nobody came.\n"
        );
        assert_eq!(
            paragraphs(&text)[2..],
            ["The Board", "Harbour House", "The sea was grey, The sky was too, and nobody came."]
        );
    }

    #[test]
    fn an_indented_line_begins_a_paragraph() {
        let text = "\
   The harbour board met on a Tuesday, as it always did, and for once every
chair was taken. Nobody had expected the lighthouse to come up at all, yet
   The keeper sat at the back and said nothing at all until he was asked by
them what he thought.
";
        assert_eq!(paragraphs(text).len(), 2);
    }

    #[test]
    fn underscores_for_italics_go_and_those_in_names_stay() {
        assert_eq!(
            paragraphs("It was _so_ late, in file_name.txt. Name: ______"),
            ["It was so late, in file_name.txt. Name:"]
        );
    }

    #[test]
    fn raised_letters_are_letters() {
        assert_eq!(paragraphs("M^{r.} and M^{rs.} Bennet, x^{2"), ["Mr. and Mrs. Bennet, x^{2"]);
    }

    #[test]
    fn a_line_that_names_a_chapter_is_a_heading() {
        let text = "Chapter 1\nChapter 2\n\nCHAPTER I.\nThe Lamp\n\nIt was late.\n\nChapter 2: The Sea\n\nChapter 2 is about the sea.\n";
        assert_eq!(
            read(text),
            [
                Piece::Heading { level: 1, text: "CHAPTER I.".into() },
                Piece::Paragraph("The Lamp".into()),
                Piece::Paragraph("It was late.".into()),
                Piece::Heading { level: 1, text: "Chapter 2: The Sea".into() },
                Piece::Paragraph("Chapter 2 is about the sea.".into()),
            ]
        );
    }

    #[test]
    fn what_stands_for_a_picture_goes_with_its_caption() {
        assert_eq!(
            paragraphs(
                "One.\n\n[Illustration:\n\nA tower\n\n[_Copyright 1894._]]\n\nTwo.[Illustration] [Illustration"
            ),
            ["One.", "Two. [Illustration"]
        );
    }

    #[test]
    fn rows_of_stars_are_not_read() {
        assert_eq!(paragraphs("One.\n\n* * * * *\n\n--------\n\nTwo.\n"), ["One.", "Two."]);
    }

    #[test]
    fn the_licence_around_a_gutenberg_book_is_left_out() {
        let text = "The Project Gutenberg eBook of A Book\n\n*** START OF THE PROJECT GUTENBERG EBOOK A BOOK ***\n\nThe book.\n\n*** END OF THE PROJECT GUTENBERG EBOOK A BOOK ***\n\nThe licence.\n";
        assert_eq!(paragraphs(text), ["The book."]);
    }

    #[test]
    fn windows_line_ends_are_line_ends() {
        assert_eq!(paragraphs("One.\r\n\r\nTwo.\r\n"), ["One.", "Two."]);
    }
}
