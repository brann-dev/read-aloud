//! The letters on one page of a PDF, put together to pieces of lines.
//!
//! A PDF has no words and no lines, only signs put on a page one by one, in any order and
//! with gaps for spaces. `hayro-interpret` runs the page's drawing program and says where
//! every sign goes; here signs that follow each other closely become a [`Span`].

use std::collections::HashMap;

use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::object::{Dict, String as PdfString};
use hayro_interpret::kurbo::{BezPath, Point};
use hayro_interpret::{BlendMode, ClipPath, Device, DrawMode, DrawProps, Image, ImageDrawProps, SoftMask};

/// Where a sign, or a row of signs, stands on the page: points from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub left: f64,
    pub right: f64,
    /// The height of the line that letters stand on.
    pub base: f64,
    /// The size of the letters.
    pub size: f64,
    /// Which of the document's fonts, by a number that says nothing else.
    pub font: usize,
}

/// Letters of one size at one height, with no wide gap between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub place: Place,
}

/// What was on a page.
#[derive(Debug, Default)]
pub struct PageText {
    pub spans: Vec<Span>,
    pub height: f64,
    /// Signs whose meaning the file does not give: they can be seen and not read.
    pub unknown: usize,
    pub pictures: usize,
}

/// Collects the text of one page while it is interpreted.
pub struct Collector<'c> {
    pub page: PageText,
    width: f64,
    /// Small numbers for the fonts of the whole document.
    fonts: &'c mut HashMap<u128, usize>,
    /// Counted down with everything that is drawn, over all pages; see [`Exhausted`].
    budget: &'c mut u64,
    /// The marked parts of the page that are open.
    marked: Vec<Marked>,
}

enum Marked {
    Plain,
    /// The page's furniture, by the file's own word: running heads, page numbers.
    Artifact,
    /// The file says in letters what the signs mean, and they stand here: a word drawn with
    /// ornaments, or the hyphen at the end of a line, which means nothing.
    Meaning {
        text: String,
        place: Option<Place>,
    },
}

/// The longest text that is believed to be the meaning of a few signs and not a description
/// of a whole passage.
const LONGEST_MEANING: usize = 24;

/// What a page's program is stopped with when it draws without end. A form that draws ten
/// others which each draw ten more is a few lines long and would take years; the
/// interpreter bounds how deep that goes and not how often, and offers no way to stop but
/// this: to unwind out of it. It is caught in `super::collect`.
pub struct Exhausted;

impl<'c> Collector<'c> {
    pub fn new(width: f64, height: f64, fonts: &'c mut HashMap<u128, usize>, budget: &'c mut u64) -> Self {
        Self { page: PageText { height, ..PageText::default() }, width, fonts, budget, marked: Vec::new() }
    }

    fn spend(&mut self, amount: usize) {
        match self.budget.checked_sub(amount as u64) {
            Some(left) => *self.budget = left,
            None => std::panic::resume_unwind(Box::new(Exhausted)),
        }
    }

    /// Adds a sign: to the last span when it goes on there, or as a new one.
    fn add(&mut self, text: &str, at: Place) {
        if let Some(Span { text: before, place: last }) = self.page.spans.last_mut() {
            let gap = at.left - last.right;
            if let Some(accent) = accent_over(before, text, gap, at.size) {
                before.push(accent);
                last.right = last.right.max(at.right);
                return;
            }
            let is_level =
                (at.base - last.base).abs() < at.size * 0.08 && (at.size - last.size).abs() < at.size * 0.05;
            if is_level && last.font == at.font && gap > -at.size * 0.4 && gap < at.size {
                if gap > at.size * WORD_GAP && !before.ends_with(' ') && !text.starts_with(' ') {
                    before.push(' ');
                }
                before.push_str(text);
                last.right = last.right.max(at.right);
                return;
            }
        }
        if !text.trim().is_empty() {
            self.page.spans.push(Span { text: text.to_string(), place: at });
        }
    }
}

/// Some programs, TeX above all, draw \u{fc} as two signs in one place: the dots, then the u.
/// When `text` lies over the last sign of `before` and one of the two is an accent, this
/// gives what `before` goes on with, and takes its accent off when that came first.
fn accent_over(before: &mut String, text: &str, gap: f64, size: f64) -> Option<char> {
    if gap > -size * 0.15 || gap < -size * 1.2 {
        return None;
    }
    let (last, next) = (before.chars().next_back()?, text.chars().next()?);
    if let Some(accent) = combining(last).filter(|_| next.is_alphabetic()) {
        before.pop();
        before.push_str(text);
        return Some(accent);
    }
    combining(next).filter(|_| last.is_alphabetic())
}

/// The accent that joins the letter before it, for one that stands by itself.
fn combining(accent: char) -> Option<char> {
    Some(match accent {
        '`' | '\u{300}' => '\u{300}',
        '\u{b4}' | '\u{301}' => '\u{301}',
        '^' | '\u{2c6}' | '\u{302}' => '\u{302}',
        '~' | '\u{2dc}' | '\u{303}' => '\u{303}',
        '\u{af}' | '\u{304}' => '\u{304}',
        '\u{2d8}' | '\u{306}' => '\u{306}',
        '\u{2d9}' | '\u{307}' => '\u{307}',
        '\u{a8}' | '\u{308}' => '\u{308}',
        '\u{2da}' | '\u{30a}' => '\u{30a}',
        '\u{2dd}' | '\u{30b}' => '\u{30b}',
        '\u{2c7}' | '\u{30c}' => '\u{30c}',
        '\u{b8}' | '\u{327}' => '\u{327}',
        '\u{2db}' | '\u{328}' => '\u{328}',
        _ => return None,
    })
}

/// What drawing a form counts for, in letters.
const FORM: usize = 20;

/// A gap this wide, in sizes of the letters, is a space between words.
pub const WORD_GAP: f64 = 0.16;

impl<'a> Device<'a> for Collector<'_> {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        self.spend(run.glyphs().len() + 1);
        if self.marked.iter().any(|part| matches!(part, Marked::Artifact)) {
            return;
        }
        let mut font = None;
        for sign in run.glyphs() {
            let to_page = props.transform * sign.transform();
            let origin = to_page * Point::ZERO;
            // A thousand units are the size of the letters.
            let across = to_page * Point::new(1000.0, 0.0) - origin;
            let up = to_page * Point::new(0.0, 1000.0) - origin;
            let size = up.hypot();
            // Text up the side of a page is a stamp or the label of a drawing.
            let is_upright = across.x > 0.0 && across.y.abs() < across.x * 0.1 && up.y < 0.0;
            let is_on_page =
                (0.0..=self.width).contains(&origin.x) && (0.0..=self.page.height).contains(&origin.y);
            if !is_upright || !is_on_page || !(1.0..=400.0).contains(&size) {
                continue;
            }
            let (key, advance) = match &**sign {
                Glyph::Outline(letter) => (letter.identifier().font_key(), letter.advance_width()),
                Glyph::Type3(letter) => (0, letter.advance_width()),
            };
            let next = self.fonts.len();
            let font = *font.get_or_insert_with(|| *self.fonts.entry(key).or_insert(next));
            let width = across.x * f64::from(advance.unwrap_or(500.0)) / 1000.0;
            let at = Place { left: origin.x, right: origin.x + width.max(0.0), base: origin.y, size, font };
            if let Some(Marked::Meaning { place, .. }) = self.marked.last_mut() {
                place.get_or_insert(at).right = at.right;
                continue;
            }
            match sign.as_unicode() {
                Some(BfString::Char(letter)) => self.add(letter.encode_utf8(&mut [0; 4]), at),
                Some(BfString::String(letters)) => self.add(&letters, at),
                None => self.page.unknown += 1,
            }
        }
    }

    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {
        self.spend(1);
        self.page.pictures += 1;
    }

    fn begin_marked_content(&mut self, tag: &[u8], properties: Option<&Dict<'_>>) {
        self.spend(1);
        let meaning = properties.and_then(|properties| properties.get::<PdfString>("ActualText"));
        let meaning = meaning.map(|text| super::string(text.as_bytes()));
        self.marked.push(match meaning {
            _ if tag == b"Artifact" => Marked::Artifact,
            Some(text) if text.chars().count() <= LONGEST_MEANING => Marked::Meaning { text, place: None },
            _ => Marked::Plain,
        });
    }

    fn end_marked_content(&mut self) {
        if let Some(Marked::Meaning { text, place: Some(place) }) = self.marked.pop() {
            self.add(&text, place);
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {
        self.spend(1);
    }

    fn push_clip_path(&mut self, _: &ClipPath) {
        // Every form that is drawn begins with one, and costs far more than a letter.
        self.spend(FORM);
    }

    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {
        self.spend(1);
    }

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}
