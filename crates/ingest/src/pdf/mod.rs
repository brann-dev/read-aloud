//! PDF: pages made to be printed, read for the text on them.

mod bounds;
mod furniture;
mod lines;
mod page;
mod prose;

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use furniture::Sheet;
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro_interpret::kurbo::{Affine, Rect};
use hayro_interpret::{Context, InterpreterCache, InterpreterSettings, RenderContent, interpret_page};
use lines::Line;
use page::{Collector, Exhausted, PageText};
use prose::Body;

use crate::limits::PDF_DRAWN;
use crate::lines::Words;
use crate::outline::{self, Piece};
use crate::{Document, IngestError, Kind, clean, decode};

pub fn read(bytes: Vec<u8>, file_title: String) -> Result<Document, IngestError> {
    bounds::check_packed(&bytes)?;
    let pdf = Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
            IngestError::Protected("the PDF asks for a password".to_string())
        }
        other => IngestError::Damaged(format!("the PDF: {other:?}")),
    })?;
    bounds::check_loaded(&pdf)?;
    let pages = collect(&pdf, PDF_DRAWN)?;
    let letters = |page: &PageText| page.spans.iter().map(|span| span.text.len()).sum::<usize>();
    let (seen, unknown) =
        (pages.iter().map(letters).sum::<usize>(), pages.iter().map(|page| page.unknown).sum::<usize>());
    if seen < 10 * pages.len() || unknown > seen {
        let pictures: usize = pages.iter().map(|page| page.pictures).sum();
        if pictures == 0 && unknown == 0 {
            return Err(IngestError::Empty);
        }
        let detail = format!(
            "{} pages, {pictures} pictures, {seen} letters, {unknown} signs without a meaning",
            pages.len()
        );
        return Err(IngestError::OnlyPictures(detail));
    }

    let mut sheets: Vec<Sheet> = pages
        .into_iter()
        .map(|page| Sheet { height: page.height, lines: lines::put_together(page.spans) })
        .collect();
    furniture::remove(&mut sheets);
    let body = Body::of(sheets.iter().flat_map(|sheet| &sheet.lines));
    let columns: Vec<Vec<Line>> = sheets.into_iter().flat_map(|sheet| lines::columns(sheet.lines)).collect();
    let words = Words::of(columns.iter().flatten().map(|line| line.text.as_str()));
    let pieces = without_repeats(prose::read(columns, body, &words));
    let pieces =
        outline::without_sections(pieces, &["references", "bibliography", "works cited", "literature cited"]);

    let stated = |value: &Option<Box<[u8]>>| {
        value.as_ref().map(|value| clean::tidy(&string(value))).filter(|value| clean::has_words(value))
    };
    let metadata = pdf.metadata();
    let title =
        stated(&metadata.title).filter(|title| is_a_title(title)).or_else(|| largest_heading(&pieces));
    Ok(Document {
        title: title.unwrap_or(file_title),
        // Often the name somebody logs in with, and then one word.
        author: stated(&metadata.author).filter(|author| author.contains(' ')),
        language: None,
        site: None,
        kind: Kind::Pdf,
        chapters: outline::chapters(pieces),
    })
}

/// Takes out what the first pages say twice (the cover, and the title page after it), and the
/// headings of lists that are not read.
fn without_repeats(pieces: Vec<Piece>) -> Vec<Piece> {
    const LISTS: [&str; 6] =
        ["contents", "table of contents", "list of figures", "list of tables", "figures", "tables"];
    const FIRST_PAGES: usize = 20;
    let mut seen = HashSet::new();
    let mut at = 0;
    let mut pieces = pieces;
    pieces.retain(|piece| {
        at += 1;
        let Piece::Heading { text, .. } = piece else { return true };
        let text = text.to_lowercase();
        !LISTS.contains(&text.as_str()) && (seen.insert(text) || at > FIRST_PAGES)
    });
    pieces
}

/// The text of all pages, unless they draw more than `most` things.
fn collect(pdf: &Pdf, most: u64) -> Result<Vec<PageText>, IngestError> {
    let draw = || {
        let cache = InterpreterCache::new();
        let mut fonts = HashMap::new();
        let mut budget = most;
        pdf.pages().iter().map(|page| collect_page(pdf, page, &cache, &mut fonts, &mut budget)).collect()
    };
    catch_unwind(AssertUnwindSafe(draw)).map_err(|reason| {
        if !reason.is::<Exhausted>() {
            // A fault in the interpreter, which the caller makes a damaged file of.
            resume_unwind(reason);
        }
        IngestError::TooLarge(format!("the PDF draws more than {most} things"))
    })
}

fn collect_page<'a>(
    pdf: &'a Pdf,
    page: &Page<'a>,
    cache: &InterpreterCache<'a>,
    fonts: &mut HashMap<u128, usize>,
    budget: &mut u64,
) -> PageText {
    let (width, height) = page.render_dimensions();
    let (width, height) = (f64::from(width), f64::from(height));
    let settings =
        InterpreterSettings { render_content: RenderContent::PAGE, ..InterpreterSettings::default() };
    let to_page = Affine::new(page.initial_transform(true).as_coeffs());
    let mut context = Context::new(to_page, Rect::new(0.0, 0.0, width, height), cache, pdf.xref(), settings);
    let mut collector = Collector::new(width, height, fonts, budget);
    interpret_page(page, &mut context, &mut collector);
    collector.page
}

/// The title that programs write into a file is often the name of the file it was made from.
fn is_a_title(stated: &str) -> bool {
    let lower = stated.to_lowercase();
    !(lower.starts_with("microsoft ")
        || lower.starts_with("untitled")
        || lower.contains(".doc")
        || lower.contains(".indd")
        || lower.ends_with(".pdf")
        || lower.ends_with(".tex")
        || lower.ends_with(".qxd")
        || !stated.contains(' '))
}

/// The heading in the largest letters among the first things in the document.
fn largest_heading(pieces: &[Piece]) -> Option<String> {
    pieces.iter().take(12).find_map(|piece| match piece {
        Piece::Heading { level: 1, text } => Some(text.clone()),
        _ => None,
    })
}

/// A text string of the file's own: UTF-16 or UTF-8 when marked, else close to Latin-1.
fn string(bytes: &[u8]) -> String {
    decode::text(bytes, Some("windows-1252")).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/common/paper.rs"]
#[allow(dead_code)]
mod paper;

#[cfg(test)]
mod tests {
    use super::paper::{line, pdf, stream};
    use super::*;

    #[test]
    fn a_pdf_that_draws_without_end_is_stopped() {
        // Each form draws the next one twenty times: 20 to the 15th in all.
        let form = |number: usize| {
            let entries = format!(
                "/Type/XObject/Subtype/Form/BBox[0 0 600 800]/Resources<</XObject<</Y {} 0 R>>>>",
                11 + number
            );
            stream(&entries, "/Y Do ".repeat(20).as_bytes())
        };
        let mut forms: Vec<Vec<u8>> = (0..15).map(form).collect();
        forms.push(stream("/Type/XObject/Subtype/Form/BBox[0 0 1 1]", b""));
        let endless = Pdf::new(pdf(&["/X0 Do".to_string()], "", &forms)).expect("well formed");
        assert!(matches!(collect(&endless, 100_000), Err(IngestError::TooLarge(_))));

        let short = Pdf::new(pdf(&[line("F1", 10.0, 60.0, 700.0, "Text")], "", &[])).expect("well formed");
        assert_eq!(collect(&short, 100_000).expect("four letters").len(), 1);
    }

    #[test]
    fn a_name_of_a_file_is_not_a_title() {
        assert!(!is_a_title("Microsoft Word - lamp.doc"));
        assert!(!is_a_title("lamp_final_2"));
        assert!(is_a_title("The Keeper's Lamp"));
    }
}
