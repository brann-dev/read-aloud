//! From spans to lines, and from lines all over a page to columns in the order of reading.

use super::page::{Place, Span, WORD_GAP};
use crate::clean;

/// One line of text in one column.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    /// Its size and font are those of most of its letters.
    pub place: Place,
    /// It begins with the small raised mark of a footnote, which is not in the text.
    pub begins_with_mark: bool,
    /// How many gaps it has that are wider than between words: a row of a table.
    pub wide_gaps: usize,
}

/// Puts the spans of a page together to lines. Two columns side by side give two lines.
pub fn put_together(spans: Vec<Span>) -> Vec<Line> {
    let mut rows: Vec<Vec<Span>> = Vec::new();
    for span in spans {
        // Programs that write PDFs draw a line in order, so its row is one of the last.
        let from = rows.len().saturating_sub(30);
        let row = rows[from..]
            .iter()
            .rposition(|row| row.last().is_some_and(|last| goes_on(&last.place, &span.place)));
        match row {
            Some(at) => rows[from + at].push(span),
            None => rows.push(vec![span]),
        }
    }
    // What was drawn out of order after all, in the order it is seen.
    rows.sort_by(|one, two| {
        let (one, two) = (one[0].place, two[0].place);
        one.base.total_cmp(&two.base).then(one.left.total_cmp(&two.left))
    });
    let mut whole: Vec<Vec<Span>> = Vec::with_capacity(rows.len());
    for row in rows {
        let from = whole.len().saturating_sub(12);
        let before = whole[from..].iter().rposition(|other| {
            other.last().zip(row.first()).is_some_and(|(last, first)| goes_on(&last.place, &first.place))
        });
        match before {
            Some(at) => whole[from + at].extend(row),
            None => whole.push(row),
        }
    }
    let mut lines: Vec<Line> = whole.iter().filter_map(|row| line(row)).collect();
    // Bold print is sometimes the same letters drawn twice, a hair apart.
    let mut last: Option<(String, Place)> = None;
    lines.retain(|line| {
        let again = last.as_ref().is_some_and(|(text, place)| {
            *text == line.text
                && (place.left - line.place.left).abs() < 2.0
                && (place.base - line.place.base).abs() < 2.0
        });
        last = Some((line.text.clone(), line.place));
        !again
    });
    lines
}

/// True when `next` stands right after `last` on one line, also as a small sign above or
/// below it, or a word after such a sign.
fn goes_on(last: &Place, next: &Place) -> bool {
    let size = last.size.max(next.size);
    let gap = next.left - last.right;
    if gap < -size * 0.3 || gap > size {
        return false;
    }
    let apart = (next.base - last.base).abs();
    apart < size * 0.12 || (apart < size * 0.6 && next.size.min(last.size) < size * 0.85)
}

fn line(row: &[Span]) -> Option<Line> {
    let main = most_common(row.iter().map(|span| (span.place, span.text.chars().count())))?;
    let mut line = Line {
        text: String::new(),
        place: Place { size: true_size(row, main), ..main },
        begins_with_mark: false,
        wide_gaps: 0,
    };
    let mut end = f64::NEG_INFINITY;
    for span in row {
        let place = span.place;
        let is_raised = place.size < main.size * 0.85 && main.base - place.base > main.size * 0.15;
        if place.left - end > main.size * WORD_GAP
            && !line.text.is_empty()
            && !line.text.ends_with(' ')
            && !is_raised
        {
            line.text.push(' ');
        }
        end = place.right;
        line.place.left = line.place.left.min(place.left);
        line.place.right = line.place.right.max(place.right);
        if is_raised && !clean::tidy(&span.text).chars().all(char::is_alphabetic) {
            line.add_raised(&span.text);
        } else {
            line.text.push_str(&span.text);
        }
    }
    line.text = clean::tidy(&without_note_signs(&line.text));
    (!line.text.is_empty()).then_some(line)
}

/// The size a line is set in. In small capitals most letters are smaller than that: they are
/// all capitals, and larger ones stand among them at the same height.
fn true_size(row: &[Span], main: Place) -> f64 {
    let is_main = |span: &&Span| (span.place.size - main.size).abs() < 0.3;
    if row.iter().filter(is_main).any(|span| span.text.contains(char::is_lowercase)) {
        return main.size;
    }
    let beside = row.iter().filter(|span| (span.place.base - main.base).abs() < main.size * 0.1);
    let largest = beside.map(|span| span.place.size).fold(main.size, f64::max);
    if largest < main.size * 1.5 { largest } else { main.size }
}

/// The text without the stars and daggers that lead to a note: they stand right behind a
/// word, at any height.
fn without_note_signs(text: &str) -> String {
    let mut before = ' ';
    text.chars()
        .filter(|sign| {
            let is_mark = matches!(sign, '*' | '\u{2020}' | '\u{2021}')
                && !before.is_whitespace()
                && !before.is_ascii_digit();
            if !is_mark {
                before = *sign;
            }
            !is_mark
        })
        .collect()
}

impl Line {
    /// A small raised number or sign: the mark of a footnote after a word, a power after a
    /// number or a single letter.
    fn add_raised(&mut self, text: &str) {
        let sign = text.trim();
        let before = self.text.trim_end();
        let letters = before.chars().rev().take_while(|sign| sign.is_alphabetic()).count();
        if before.is_empty() {
            self.begins_with_mark = true;
        } else if before.ends_with(|last: char| last.is_ascii_digit()) || (1..=2).contains(&letters) {
            self.text.extend(sign.chars().map(clean::raised));
        } else if text.ends_with(' ') {
            self.text.push(' ');
        }
    }
}

/// The place with the size and font of most letters.
fn most_common(places: impl Iterator<Item = (Place, usize)>) -> Option<Place> {
    let mut found: Vec<(Place, usize)> = Vec::new();
    for (place, letters) in places {
        let is_same = |other: &Place| other.font == place.font && (other.size - place.size).abs() < 0.3;
        if let Some((_, count)) = found.iter_mut().find(|(other, _)| is_same(other)) {
            *count += letters;
        } else if found.len() < 50 {
            found.push((place, letters));
        }
    }
    found.into_iter().max_by_key(|(_, count)| *count).map(|(place, _)| place)
}

/// Puts the lines of a page into columns, in the order they are read. A heading or a
/// picture's caption across the page stands between the columns above it and those below.
pub fn columns(lines: Vec<Line>) -> Vec<Vec<Line>> {
    let mut found = Vec::new();
    divide(lines, 0, &mut found);
    found
}

/// Newspapers have six columns; three cuts give eight.
const MOST_CUTS: usize = 3;
/// Fewer lines than this side by side are a row of names or the end of a table, no columns.
const FEWEST_LINES: usize = 3;

fn divide(mut lines: Vec<Line>, cuts: usize, found: &mut Vec<Vec<Line>>) {
    lines.sort_by(|one, two| {
        one.place.base.total_cmp(&two.place.base).then(one.place.left.total_cmp(&two.place.left))
    });
    let gutter = if cuts < MOST_CUTS { gutter(&lines) } else { None };
    let Some(gutter) = gutter else {
        if let Some(at) = where_columns_begin_or_end(&lines).filter(|_| cuts < MOST_CUTS) {
            let below = lines.split_off(at);
            divide(lines, cuts + 1, found);
            divide(below, cuts + 1, found);
        } else if !lines.is_empty() {
            found.push(rows(lines));
        }
        return;
    };
    let mut across: Vec<Line> = Vec::new();
    let mut left: Vec<Line> = Vec::new();
    let mut right: Vec<Line> = Vec::new();
    let end_band = |left: &mut Vec<Line>, right: &mut Vec<Line>, found: &mut Vec<Vec<Line>>| {
        let (one, two) = (std::mem::take(left), std::mem::take(right));
        if one.len().min(two.len()) < FEWEST_LINES
            && !one.is_empty()
            && !two.is_empty()
            && one.len().max(two.len()) < 8
        {
            let mut both = one;
            both.extend(two);
            both.sort_by(|one, two| {
                one.place.base.total_cmp(&two.place.base).then(one.place.left.total_cmp(&two.place.left))
            });
            found.push(rows(both));
        } else {
            divide(one, cuts + 1, found);
            divide(two, cuts + 1, found);
        }
    };
    for line in lines {
        if line.place.left < gutter && line.place.right > gutter {
            // A heading over text across the page stands at its left and crosses nothing.
            if across.is_empty() {
                while let Some(heading) = heading_at_the_end(&mut left, &right) {
                    across.insert(0, heading);
                }
            }
            end_band(&mut left, &mut right, found);
            across.push(line);
            continue;
        }
        if !across.is_empty() {
            found.push(rows(std::mem::take(&mut across)));
        }
        if line.place.right <= gutter { left.push(line) } else { right.push(line) }
    }
    end_band(&mut left, &mut right, found);
    if !across.is_empty() {
        found.push(rows(across));
    }
}

/// Takes the last line of the left column when it stands below all of the right one and
/// apart from the line before it.
fn heading_at_the_end(left: &mut Vec<Line>, right: &[Line]) -> Option<Line> {
    let [.., before, last] = left.as_slice() else { return None };
    let is_below = right.last().is_none_or(|right| right.place.base < last.place.base);
    let is_apart =
        last.place.font != before.place.font || last.place.base - before.place.base > last.place.size * 1.8;
    if is_below && is_apart { left.pop() } else { None }
}

/// Where a page of text across becomes one of columns, or the other way round, when it has
/// both: at one of its larger gaps.
fn where_columns_begin_or_end(lines: &[Line]) -> Option<usize> {
    const TRIED: usize = 8;
    let mut gaps: Vec<(usize, f64)> = lines
        .windows(2)
        .enumerate()
        .map(|(at, pair)| (at + 1, (pair[1].place.base - pair[0].place.base) / pair[1].place.size))
        .filter(|(_, gap)| *gap > 1.4)
        .collect();
    gaps.sort_by(|one, two| two.1.total_cmp(&one.1));
    gaps.into_iter().take(TRIED).map(|(at, _)| at).find(|at| {
        let (above, below) = lines.split_at(*at);
        gutter(above).is_some() || gutter(below).is_some()
    })
}

/// The middle of the white strip between two columns, or `None` when the lines are one.
fn gutter(lines: &[Line]) -> Option<f64> {
    const STRIPS: usize = 300;
    if lines.len() < 2 * FEWEST_LINES {
        return None;
    }
    let left = lines.iter().map(|line| line.place.left).fold(f64::INFINITY, f64::min);
    let right = lines.iter().map(|line| line.place.right).fold(f64::NEG_INFINITY, f64::max);
    let strip = (right - left) / STRIPS as f64;
    if strip <= 0.0 {
        return None;
    }
    // How many lines cross each narrow strip of the page.
    let number = |x: f64| (((x - left) / strip) as usize).min(STRIPS - 1);
    let mut changes = vec![0_i64; STRIPS + 1];
    for line in lines {
        changes[number(line.place.left)] += 1;
        changes[number(line.place.right) + 1] -= 1;
    }
    let mut crossing = Vec::with_capacity(STRIPS);
    let mut count = 0;
    for change in &changes[..STRIPS] {
        count += change;
        crossing.push(count);
    }
    let inner = STRIPS / 6..STRIPS - STRIPS / 6;
    let fewest = *crossing[inner.clone()].iter().min()?;
    if fewest as usize * 10 > lines.len() * 3 {
        return None;
    }
    // The widest run of strips that no more lines cross than must.
    let mut widest = 0..0;
    let mut run = inner.start..inner.start;
    for (at, count) in crossing.iter().enumerate().take(inner.end).skip(inner.start) {
        if *count > fewest {
            run = at + 1..at + 1;
            continue;
        }
        run.end = at + 1;
        if run.len() > widest.len() {
            widest = run.clone();
        }
    }
    let middle = left + strip * (widest.start + widest.end) as f64 / 2.0;
    let (one, two): (Vec<&Line>, Vec<&Line>) = lines
        .iter()
        .filter(|line| is_running_text(line) && (line.place.right <= middle || line.place.left >= middle))
        .partition(|line| line.place.right <= middle);
    stand_side_by_side(&one, &two).then_some(middle)
}

/// True for lines of running text. The numbers beside a table of contents, the names in the
/// first column of a table and the labels of a drawing are too short to make a column; but
/// a short line that begins in the middle of a sentence is one of a narrow column.
fn is_running_text(line: &Line) -> bool {
    let goes_on = line.text.starts_with(char::is_lowercase)
        && line.text.chars().filter(|sign| sign.is_alphabetic()).count() > 3;
    goes_on || line.place.right - line.place.left > line.place.size * 9.0
}

fn stand_side_by_side(one: &[&Line], two: &[&Line]) -> bool {
    if one.len().min(two.len()) < FEWEST_LINES {
        return false;
    }
    let reach = |lines: &[&Line]| {
        let bases = lines.iter().map(|line| line.place.base);
        (bases.clone().fold(f64::INFINITY, f64::min), bases.fold(f64::NEG_INFINITY, f64::max))
    };
    let ((top, bottom), (other_top, other_bottom)) = (reach(one), reach(two));
    bottom.min(other_bottom) - top.max(other_top) > 0.3 * (bottom - top).min(other_bottom - other_top)
}

fn ends_in_a_mark(text: &str) -> bool {
    text.ends_with(['.', ',', ';', ':', '!', '?'])
}

/// Joins what stands at one height in a column: the cells of a row of a table, or names.
fn rows(lines: Vec<Line>) -> Vec<Line> {
    let mut rows: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        match rows.last_mut() {
            Some(row)
                if (row.place.base - line.place.base).abs() < row.place.size * 0.3
                    && line.place.left >= row.place.right =>
            {
                row.text.push_str(if ends_in_a_mark(&row.text) { " " } else { ", " });
                row.text.push_str(&line.text);
                row.place.right = line.place.right;
                row.wide_gaps += 1 + line.wide_gaps;
            }
            _ => rows.push(line),
        }
    }
    rows
}
