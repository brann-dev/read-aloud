//! From columns of lines to headings and paragraphs, and what is not read of them.
//!
//! A page is made for the eye, and much on it cannot be listened to. Left out are, as in
//! the other formats, what belongs to pictures and the notes at the foot of a page; and
//! what a PDF gives only as loose signs: labels in drawings, formulas set apart, tables of
//! numbers, lines of a table of contents.

use super::lines::Line;
use crate::clean;
use crate::lines::Words;
use crate::outline::Piece;

/// What the document is set in, for the most part.
#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub size: f64,
    pub font: usize,
}

impl Body {
    /// The size and font of most letters.
    pub fn of<'a>(lines: impl Iterator<Item = &'a Line>) -> Self {
        let mut found: std::collections::HashMap<(i64, usize), usize> = std::collections::HashMap::new();
        for line in lines {
            *found.entry(((line.place.size * 4.0).round() as i64, line.place.font)).or_default() +=
                line.text.len();
        }
        let most = found.into_iter().max_by_key(|((size, font), letters)| (*letters, *size, *font));
        let (size, font) = most.map_or((40, 0), |(key, _)| key);
        Self { size: size as f64 / 4.0, font }
    }
}

/// Lines that belong together.
#[derive(Debug, Clone)]
struct Paragraph {
    text: String,
    size: f64,
    font: usize,
    lines: usize,
    wide_gaps: usize,
    begins_with_mark: bool,
    /// How far below the line before it begins, in sizes of its letters.
    gap: f64,
    /// It stands in the middle of the column.
    is_centred: bool,
    /// Its last line goes to the edge of the column, so that more could follow.
    is_full: bool,
    kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Heading,
    /// A few words smaller than the text: the end of a caption, a label, or a short paragraph
    /// among others in small print. What is beside it decides.
    SmallPrint,
    LeftOut,
}

/// Reads all columns of a document, in order.
pub fn read(columns: Vec<Vec<Line>>, body: Body, words: &Words) -> Vec<Piece> {
    let mut found: Vec<Paragraph> = Vec::new();
    let mut in_a_note = false;
    for column in columns {
        let mut paragraphs = paragraphs(&column, words);
        for paragraph in &mut paragraphs {
            paragraph.kind = kind(paragraph, body);
        }
        let unfinished =
            found.last().filter(|last| last.kind == Kind::Text && !ends(&last.text)).map(|last| last.size);
        decide_small_print(&mut paragraphs, unfinished);
        in_a_note = leave_out_notes(&mut paragraphs, body, in_a_note);
        let paragraphs = whole_headings(paragraphs);
        let mut paragraphs =
            paragraphs.into_iter().filter(|paragraph| paragraph.kind != Kind::LeftOut).peekable();
        // A sentence that the end of a column or a page broke goes on.
        if let (Some(last), Some(first)) = (found.last_mut(), paragraphs.peek())
            && last.kind == Kind::Text
            && first.kind == Kind::Text
            && (!ends(&last.text) || last.text.ends_with(';') && first.text.starts_with(char::is_lowercase))
            && (last.size - first.size).abs() < body.size * 0.06
        {
            words.join(&mut last.text, &first.text);
            paragraphs.next();
        }
        found.extend(paragraphs);
    }
    let sizes = heading_sizes(&found, body);
    found
        .into_iter()
        .map(|paragraph| {
            let text = clean::tidy(&paragraph.text);
            match paragraph.kind {
                Kind::Heading => Piece::Heading { level: level(paragraph.size, &sizes), text },
                _ => Piece::Paragraph(without_bullet(text)),
            }
        })
        .collect()
}

/// Cuts a column into paragraphs.
fn paragraphs(column: &[Line], words: &Words) -> Vec<Paragraph> {
    let Some(measure) = Measure::of(column) else { return Vec::new() };
    let mut found: Vec<Paragraph> = Vec::new();
    let mut before: Option<&Line> = None;
    for line in column {
        let goes_on = before.is_some_and(|before| {
            found.last().is_some_and(|paragraph| measure.goes_on(paragraph.lines, before, line))
        });
        match found.last_mut().filter(|_| goes_on) {
            Some(paragraph) => {
                words.join(&mut paragraph.text, &line.text);
                paragraph.lines += 1;
                paragraph.wide_gaps += line.wide_gaps;
                paragraph.is_full = measure.is_full(line);
            }
            None => found.push(Paragraph {
                text: line.text.clone(),
                size: line.place.size,
                font: line.place.font,
                lines: 1,
                wide_gaps: line.wide_gaps,
                begins_with_mark: line.begins_with_mark,
                gap: before
                    .map_or(f64::INFINITY, |before| (line.place.base - before.place.base) / line.place.size),
                is_centred: measure.is_centred(line),
                is_full: measure.is_full(line),
                kind: Kind::Text,
            }),
        }
        before = Some(line);
    }
    found
}

/// The edges of a column and the distance between its lines.
struct Measure {
    left: f64,
    right: f64,
    leading: f64,
    /// Paragraphs here begin with an indent, so that a line without one begins none.
    has_indents: bool,
}

impl Measure {
    fn of(column: &[Line]) -> Option<Self> {
        let middle = |mut values: Vec<f64>, part: usize| {
            values.sort_by(f64::total_cmp);
            values.get(values.len() * part / 100).copied()
        };
        let left = middle(column.iter().map(|line| line.place.left).collect(), 20)?;
        let right = middle(column.iter().map(|line| line.place.right).collect(), 85)?;
        let steps =
            column.windows(2).map(|pair| (pair[1].place.base - pair[0].place.base) / pair[1].place.size);
        let leading = middle(steps.filter(|step| (0.8..2.6).contains(step)).collect(), 40).unwrap_or(1.2);
        let is_indented = |line: &Line| (0.8..4.0).contains(&((line.place.left - left) / line.place.size));
        let indents = column.windows(3).filter(|three| {
            !is_indented(&three[0])
                && is_indented(&three[1])
                && !is_indented(&three[2])
                && ends(&three[0].text)
        });
        Some(Self { left, right, leading, has_indents: indents.count() > 1 })
    }

    fn is_centred(&self, line: &Line) -> bool {
        let (before, after) = (line.place.left - self.left, self.right - line.place.right);
        before > line.place.size * 2.0 && (before - after).abs() < line.place.size * 1.5
    }

    fn is_full(&self, line: &Line) -> bool {
        self.right - line.place.right < line.place.size * 1.5
            && line.place.left - self.left < line.place.size * 1.5
    }

    /// True when `line` is in the same paragraph as the line `before` it, which is the
    /// last of `lines`.
    fn goes_on(&self, lines: usize, before: &Line, line: &Line) -> bool {
        let size = before.place.size;
        let step = (line.place.base - before.place.base) / line.place.size.max(size);
        if (line.place.size - size).abs() > size * 0.08 || step < 0.3 || step > self.leading * 1.3 + 0.1 {
            return false;
        }
        let is_dash = line.text.starts_with(['-', '\u{2013}']) && !ends(&before.text);
        if line.begins_with_mark || (starts_with_bullet(&line.text) && !is_dash) {
            return false;
        }
        let indent = line.place.left - before.place.left;
        let left_free = self.right - before.place.right;
        let first_word = line.text.split(' ').next().map_or(0, |word| word.chars().count());
        // Would the next word have fitted? Letters are about half as wide as they are high.
        let was_ended = left_free > size * (1.5 + 0.5 * first_word as f64);
        if ends(&before.text) {
            let is_indented = indent > size * 0.8 && line.place.left - self.left > size * 0.8;
            let hung_before = lines > 1 && indent < -size * 0.8;
            let was_last = was_ended && !self.has_indents && left_free > (self.right - self.left) * 0.12;
            return !(is_indented || hung_before || was_last);
        }
        !(was_ended && (line.place.font != before.place.font || !line.text.starts_with(char::is_lowercase)))
    }
}

/// True when a text ends as a sentence does.
fn ends(text: &str) -> bool {
    text.trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}', ')', ']', ' '])
        .ends_with(['.', '!', '?', ':', ';'])
}

fn starts_with_bullet(text: &str) -> bool {
    text.starts_with(['\u{2022}', '\u{25cf}', '\u{25aa}', '\u{25a0}', '\u{25e6}', '\u{2023}', '\u{b7}'])
        || text.starts_with("\u{2013} ")
        || text.starts_with("- ")
}

fn without_bullet(text: String) -> String {
    if !starts_with_bullet(&text) {
        return text;
    }
    let entry = text
        .trim_start_matches(|sign: char| !sign.is_alphanumeric() && !matches!(sign, '"' | '\u{201c}' | '('));
    clean::as_sentence(entry.to_string())
}

fn kind(paragraph: &Paragraph, body: Body) -> Kind {
    let text = paragraph.text.as_str();
    let words: Vec<&str> = text.split(' ').collect();
    let is_word = |word: &&&str| word.chars().filter(|sign| sign.is_alphabetic()).count() >= 3;
    let real_words = words.iter().filter(is_word).count();
    let has_number = |word: &&&str| word.contains(|sign: char| sign.is_ascii_digit());
    let numbers = words.iter().filter(has_number).count();
    let is_smaller = paragraph.size < body.size * 0.93;
    let is_larger = paragraph.size > body.size * 1.08;

    let is_in_body = paragraph.font == body.font && (paragraph.size - body.size).abs() < body.size * 0.05;
    if is_in_body
        && paragraph.is_centred
        && !text.is_empty()
        && text.bytes().all(|byte| b"IVX".contains(&byte))
    {
        // Sections that have only a number.
        return Kind::Heading;
    }
    if real_words == 0 && !(is_in_body && ends(text) && !text.contains('=')) {
        // An axis, a formula, a cell; but not "601 U. S. 7 (2023).", the end of a sentence.
        return Kind::LeftOut;
    }
    if words.len() <= 3 && numbers * 2 >= words.len() && !ends(text) && !is_larger {
        // "NIN [25]": a name in the first column of a table.
        return Kind::LeftOut;
    }
    if is_caption(text) || has_leaders(text) || text.to_lowercase().starts_with("continued on next page") {
        return Kind::LeftOut;
    }
    if paragraph.wide_gaps > 0 && numbers * 3 >= words.len() {
        // Rows of numbers.
        return Kind::LeftOut;
    }
    if paragraph.wide_gaps > 0 && !is_larger && words.len() < 12 && !ends(text) {
        // The head of a table.
        return Kind::LeftOut;
    }
    if real_words <= 2 && text.contains(['=', '\u{2211}', '\u{222b}', '\u{2264}', '\u{2265}']) {
        // A formula set apart, with its number behind it.
        return Kind::LeftOut;
    }
    if is_smaller && (paragraph.wide_gaps > 0 || numbers * 3 >= words.len()) {
        return Kind::LeftOut;
    }
    if is_smaller && words.len() < 20 {
        return Kind::SmallPrint;
    }
    let stands_out = is_larger || paragraph.font != body.font;
    if stands_out
        && text.starts_with(|sign: char| {
            sign.is_alphanumeric() || matches!(sign, '"' | '\u{201c}' | '(' | '\u{a7}')
        })
        && !is_smaller
        && words.len() <= 20
        && paragraph.lines <= 4
        && (is_larger || !(ends(text) || paragraph.is_full))
        && !starts_with_bullet(text)
    {
        return Kind::Heading;
    }
    Kind::Text
}

/// "Figure 3. The lamp", "Table 2: Heights": the name of a picture or a table, and not a
/// sentence about one ("Figure 3 shows").
fn is_caption(text: &str) -> bool {
    let mut words = text.split(' ');
    let kind = words.next().unwrap_or_default().trim_end_matches('.').to_lowercase();
    let number = words.next().unwrap_or_default();
    let is_number = |text: &str| {
        text.starts_with(|sign: char| sign.is_ascii_digit() || sign.is_ascii_uppercase())
            && text.chars().any(|sign| sign.is_ascii_digit() || "IVX".contains(sign))
    };
    let is_kind = matches!(
        kind.as_str(),
        "figure" | "fig" | "table" | "exhibit" | "chart" | "plate" | "scheme" | "algorithm"
    );
    is_kind
        && is_number(number)
        && (number.ends_with(['.', ':'])
            || words.next().is_none_or(|next| next.starts_with(char::is_uppercase)))
}

/// The dots of a table of contents, which lead to a page number.
fn has_leaders(text: &str) -> bool {
    text.contains("....") || text.contains(". . . .")
}

/// Leaves out the notes at the foot of a column: small print from the first mark of a note
/// down to the end. `goes_on` when the column before ended in the middle of a note, whose
/// rest then stands here without a mark. Returns the same for the next column.
fn leave_out_notes(paragraphs: &mut [Paragraph], body: Body, goes_on: bool) -> bool {
    let is_small = |paragraph: &Paragraph| paragraph.size < body.size * 0.93;
    let small_from = paragraphs.iter().rposition(|paragraph| !is_small(paragraph)).map_or(0, |last| last + 1);
    let is_note = |paragraph: &Paragraph| {
        let begins_with_sign = |sign: char| sign.is_ascii_digit() || "*\u{2020}\u{2021}\u{a7}".contains(sign);
        // Some type a rule of dashes above the rest of a note.
        paragraph.begins_with_mark
            || paragraph.text.starts_with(begins_with_sign)
            || paragraph.text.starts_with("\u{2014}\u{2014}")
    };
    let small = &mut paragraphs[small_from..];
    let first = if goes_on && !small.is_empty() { Some(0) } else { small.iter().position(is_note) };
    let Some(first) = first else { return false };
    for note in &mut small[first..] {
        note.kind = Kind::LeftOut;
    }
    small.last().is_some_and(|note| !ends(&note.text))
}

/// Keeps a few words in small print when they stand among text as small, or go on with it
/// from the column before (`unfinished` is the size of a paragraph that broke off there).
fn decide_small_print(paragraphs: &mut [Paragraph], unfinished: Option<f64>) {
    let mut before = unfinished;
    for at in 0..paragraphs.len() {
        let size = paragraphs[at].size;
        if paragraphs[at].kind == Kind::SmallPrint {
            let after = paragraphs.get(at + 1).filter(|next| next.kind == Kind::Text).map(|next| next.size);
            let is_among_text =
                [before, after].iter().flatten().any(|other| (other - size).abs() < size * 0.03);
            paragraphs[at].kind = if is_among_text { Kind::Text } else { Kind::LeftOut };
        }
        before = (paragraphs[at].kind == Kind::Text).then_some(size);
    }
}

/// Joins the lines of a heading, each of which looks like the end of a paragraph.
fn whole_headings(paragraphs: Vec<Paragraph>) -> Vec<Paragraph> {
    let mut found: Vec<Paragraph> = Vec::with_capacity(paragraphs.len());
    for paragraph in paragraphs {
        if paragraph.kind == Kind::Heading
            && paragraph.gap < 1.7
            && !paragraph.text.starts_with(|sign: char| sign.is_ascii_digit())
            && let Some(last) = found.last_mut()
            && last.kind == Kind::Heading
            && last.font == paragraph.font
            && (last.size - paragraph.size).abs() < 0.3
        {
            last.text.push(' ');
            last.text.push_str(&paragraph.text);
        } else {
            found.push(paragraph);
        }
    }
    found
}

/// The sizes that headings have, the largest first. One in the size of the text, told by
/// its font, comes after all of them.
fn heading_sizes(paragraphs: &[Paragraph], body: Body) -> Vec<f64> {
    let mut sizes: Vec<f64> = Vec::new();
    for paragraph in paragraphs.iter().filter(|paragraph| paragraph.kind == Kind::Heading) {
        let size = paragraph.size.max(body.size);
        if !sizes.iter().any(|known| (known - size).abs() < body.size * 0.06) {
            sizes.push(size);
        }
    }
    sizes.sort_by(|one, two| two.total_cmp(one));
    sizes
}

fn level(size: f64, sizes: &[f64]) -> u8 {
    let nearest = sizes
        .iter()
        .enumerate()
        .min_by(|(_, one), (_, two)| (*one - size).abs().total_cmp(&(*two - size).abs()))
        .map_or(0, |(at, _)| at);
    u8::try_from(nearest + 1).unwrap_or(u8::MAX)
}
