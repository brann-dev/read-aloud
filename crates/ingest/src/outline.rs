//! From headings and paragraphs, in reading order, to chapters.

use crate::{Block, Chapter};

/// What a reader of a format finds, one after another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// `level` counts from 1, the largest; a document's own title is 0 where it is marked.
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
}

impl Piece {
    pub fn text(&self) -> &str {
        match self {
            Self::Heading { text, .. } | Self::Paragraph(text) => text,
        }
    }

    pub fn into_text(self) -> String {
        match self {
            Self::Heading { text, .. } | Self::Paragraph(text) => text,
        }
    }

    fn level(&self) -> Option<u8> {
        match self {
            Self::Heading { level, .. } => Some(*level),
            Self::Paragraph(_) => None,
        }
    }
}

/// The heading that is the document's title: the largest one, when there is one of that
/// size and nothing stands before it.
pub fn title(pieces: &[Piece]) -> Option<&str> {
    let first = pieces.first()?;
    let largest = pieces.iter().filter_map(Piece::level).min()?;
    let alone = pieces.iter().filter(|piece| piece.level() == Some(largest)).count() == 1;
    (first.level() == Some(largest) && alone).then(|| first.text())
}

/// Chapters begin at the largest headings of which there are two or more, and at any that
/// are larger. The title is not one of them. Headings with no text of their own ("Part
/// One") belong to the chapter that follows.
pub fn chapters(pieces: Vec<Piece>) -> Vec<Chapter> {
    let after_title = usize::from(title(&pieces).is_some());
    let mut levels: Vec<u8> = pieces[after_title..].iter().filter_map(Piece::level).collect();
    levels.sort_unstable();
    let smallest = levels.get(1).copied();
    let mut chapters: Vec<Chapter> = Vec::new();
    for (at, piece) in pieces.into_iter().enumerate() {
        let begins = at >= after_title
            && smallest.zip(piece.level()).is_some_and(|(smallest, level)| level <= smallest);
        let has_text = chapters.last().is_none_or(|chapter: &Chapter| {
            chapter.blocks.iter().any(|block| matches!(block, Block::Paragraph(_)))
        });
        if chapters.is_empty() || (begins && has_text) {
            chapters.push(Chapter { title: None, blocks: Vec::new() });
        }
        if let Some(chapter) = chapters.last_mut() {
            if begins {
                chapter.title = Some(piece.text().to_string());
            }
            chapter.blocks.push(piece.into());
        }
    }
    for chapter in &mut chapters {
        chapter.title = chapter.title.take().or_else(|| first_heading(&chapter.blocks));
    }
    chapters
}

/// The first heading of a chapter, when nothing is read before it.
pub fn first_heading(blocks: &[Block]) -> Option<String> {
    match blocks.first() {
        Some(Block::Heading(text)) => Some(text.clone()),
        _ => None,
    }
}

/// Takes out headings with nothing under them: what stood there was a picture, a list of
/// references or something else that is not read.
pub fn without_empty_headings(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut kept: Vec<Piece> = Vec::with_capacity(pieces.len());
    // From the end: a heading stays when a paragraph follows before one as large.
    let mut has_text_under: u8 = 0;
    for piece in pieces.into_iter().rev() {
        match piece.level() {
            None => {
                has_text_under = u8::MAX;
                kept.push(piece);
            }
            Some(level) if level < has_text_under => {
                has_text_under = level;
                kept.push(piece);
            }
            Some(_) => {}
        }
    }
    kept.reverse();
    kept
}

/// Takes out sections with one of these names: from the heading to the next as large.
pub fn without_sections(pieces: Vec<Piece>, names: &[&str]) -> Vec<Piece> {
    let mut inside: Option<u8> = None;
    let mut kept = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if let Piece::Heading { level, text } = &piece {
            // "7. References", "REFERENCES"
            let name = text.trim_matches(|sign: char| !sign.is_alphabetic()).to_lowercase();
            if names.contains(&name.as_str()) {
                inside = Some(inside.map_or(*level, |around| around.min(*level)));
            } else if inside.is_some_and(|around| *level <= around) {
                inside = None;
            }
        }
        if inside.is_none() {
            kept.push(piece);
        }
    }
    kept
}

impl From<Piece> for Block {
    fn from(piece: Piece) -> Self {
        match piece {
            Piece::Heading { text, .. } => Self::Heading(text),
            Piece::Paragraph(text) => Self::Paragraph(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading(level: u8, text: &str) -> Piece {
        Piece::Heading { level, text: text.to_string() }
    }

    fn paragraph(text: &str) -> Piece {
        Piece::Paragraph(text.to_string())
    }

    fn titles(chapters: &[Chapter]) -> Vec<Option<&str>> {
        chapters.iter().map(|chapter| chapter.title.as_deref()).collect()
    }

    #[test]
    fn one_large_heading_is_the_title_and_the_next_size_begins_chapters() {
        let pieces = vec![
            heading(1, "The Book"),
            paragraph("Before."),
            heading(2, "One"),
            paragraph("a"),
            heading(3, "Inside one"),
            paragraph("b"),
            heading(2, "Two"),
            paragraph("c"),
        ];
        assert_eq!(title(&pieces), Some("The Book"));
        let chapters = chapters(pieces);
        assert_eq!(titles(&chapters), [Some("The Book"), Some("One"), Some("Two")]);
        assert_eq!(chapters[1].blocks.len(), 4, "a smaller heading stays inside its chapter");
    }

    #[test]
    fn several_large_headings_are_chapters_and_none_is_the_title() {
        let pieces =
            vec![paragraph("Before."), heading(1, "One"), paragraph("a"), heading(1, "Two"), paragraph("b")];
        assert_eq!(title(&pieces), None);
        assert_eq!(titles(&chapters(pieces)), [None, Some("One"), Some("Two")]);
    }

    #[test]
    fn a_single_heading_larger_than_the_others_begins_a_chapter_too() {
        let pieces = vec![
            heading(2, "One"),
            paragraph("a"),
            heading(2, "Two"),
            paragraph("b"),
            heading(1, "Appendix"),
            paragraph("c"),
        ];
        assert_eq!(titles(&chapters(pieces)), [Some("One"), Some("Two"), Some("Appendix")]);
    }

    #[test]
    fn a_heading_without_text_belongs_to_the_chapter_after_it() {
        let pieces = vec![
            paragraph("Before."),
            heading(1, "Part One"),
            heading(1, "The Lamp"),
            paragraph("a"),
            heading(1, "The Sea"),
            paragraph("b"),
        ];
        let chapters = chapters(pieces);
        assert_eq!(titles(&chapters), [None, Some("The Lamp"), Some("The Sea")]);
        assert_eq!(chapters[1].text(), "Part One\n\nThe Lamp\n\na");
    }

    #[test]
    fn a_text_without_headings_is_one_chapter() {
        assert_eq!(chapters(vec![paragraph("a"), paragraph("b")]).len(), 1);
        assert_eq!(
            chapters(vec![heading(1, "T"), paragraph("a"), heading(2, "Only one"), paragraph("b")]).len(),
            1
        );
        assert!(chapters(Vec::new()).is_empty());
    }

    #[test]
    fn a_section_goes_up_to_the_next_as_large() {
        let pieces = vec![
            heading(1, "One"),
            paragraph("a"),
            heading(1, "7. REFERENCES"),
            paragraph("A book."),
            heading(2, "Printed"),
            paragraph("Another."),
            heading(1, "Appendix"),
            paragraph("b"),
        ];
        let kept: Vec<String> =
            without_sections(pieces, &["references"]).into_iter().map(Piece::into_text).collect();
        assert_eq!(kept, ["One", "a", "Appendix", "b"]);
    }

    #[test]
    fn a_heading_with_nothing_under_it_goes() {
        let pieces = vec![
            heading(2, "Kept"),
            heading(3, "Kept too"),
            paragraph("a"),
            heading(3, "Pictures"),
            heading(2, "References"),
        ];
        let kept: Vec<String> = without_empty_headings(pieces).into_iter().map(Piece::into_text).collect();
        assert_eq!(kept, ["Kept", "Kept too", "a"]);
    }
}
