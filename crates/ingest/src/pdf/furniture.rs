//! What stands on every page and belongs to none: running heads, running feet, page numbers.

use std::collections::HashMap;

use super::lines::Line;

/// The part of a page, at its top and at its bottom, where running heads stand. Small pages
/// printed on large sheets have them far in.
const HEADS: f64 = 0.2;
/// The same for page numbers, which are told by less.
const NUMBERS: f64 = 0.12;

/// One page: its lines and its height.
pub struct Sheet {
    pub lines: Vec<Line>,
    pub height: f64,
}

/// Takes them out. A running head is told by standing on several pages at the same height
/// with the same words, numbers aside; a page number by standing alone.
pub fn remove(sheets: &mut [Sheet]) {
    let mut seen: HashMap<(String, i64), usize> = HashMap::new();
    for sheet in sheets.iter() {
        for line in sheet.lines.iter().filter(|line| is_within(HEADS, line, sheet.height)) {
            *seen.entry(key(line)).or_default() += 1;
        }
    }
    // Twice is enough in a short document; in a long one a chapter's name stands on a few.
    let enough = if sheets.len() < 6 { 2 } else { 3 };
    for sheet in sheets {
        let height = sheet.height;
        sheet.lines.retain(|line| {
            let (words, at) = key(line);
            let times: usize = (at - 1..=at + 1).filter_map(|at| seen.get(&(words.clone(), at))).sum();
            !(times >= enough && is_within(HEADS, line, height)
                || is_page_number(&line.text) && is_within(NUMBERS, line, height))
        });
    }
}

fn is_within(margin: f64, line: &Line, height: f64) -> bool {
    line.place.base < height * margin || line.place.base > height * (1.0 - margin)
}

/// The words of a line with all numbers alike, and its height in steps of four points.
fn key(line: &Line) -> (String, i64) {
    let mut words = String::with_capacity(line.text.len());
    for sign in line.text.chars() {
        if !sign.is_ascii_digit() {
            words.extend(sign.to_lowercase());
        } else if !words.ends_with('#') {
            words.push('#');
        }
    }
    (words, (line.place.base / 4.0).round() as i64)
}

/// `12`, `- 12 -`, `xiv`, `Page 12`, `Page 12 of 30`, `12/30`.
fn is_page_number(text: &str) -> bool {
    let text = text.to_lowercase();
    let mut numbers = 0;
    let parts = text.split(|sign: char| !sign.is_alphanumeric()).filter(|part| !part.is_empty());
    for part in parts {
        let is_number = part.len() <= 4 && part.bytes().all(|byte| byte.is_ascii_digit());
        // Up to xxxix; with l and c among them "civil" is a number too.
        let is_roman = part.len() <= 7 && part.bytes().all(|byte| b"ivx".contains(&byte));
        if is_number || is_roman {
            numbers += 1;
        } else if !matches!(part, "page" | "p" | "of" | "pg" | "seite" | "von") {
            return false;
        }
    }
    (1..=2).contains(&numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_numbers_are_told_from_words() {
        for number in ["12", "- 12 -", "xiv", "Page 12", "Page 12 of 30", "12/30", "p. 3"] {
            assert!(is_page_number(number), "{number}");
        }
        for text in ["12 lamps", "Chapter 12", "1987 1988 1989", "page", "civil"] {
            assert!(!is_page_number(text), "{text}");
        }
    }
}
