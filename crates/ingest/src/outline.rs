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

/// Chapters begin at the largest headings, or at the next size when the largest is the
/// title. One heading does not make chapters: it takes two.
pub fn chapters(pieces: Vec<Piece>) -> Vec<Chapter> {
    let after_title = usize::from(title(&pieces).is_some());
    let begins = pieces[after_title..].iter().filter_map(Piece::level).min().filter(|largest| {
        pieces[after_title..].iter().filter(|piece| piece.level() == Some(*largest)).count() > 1
    });
    let mut chapters: Vec<Chapter> = Vec::new();
    for (at, piece) in pieces.into_iter().enumerate() {
        if chapters.is_empty() || (at >= after_title && begins.is_some() && piece.level() == begins) {
            chapters.push(Chapter { title: None, blocks: Vec::new() });
        }
        if let Some(chapter) = chapters.last_mut() {
            chapter.blocks.push(piece.into());
        }
    }
    for chapter in &mut chapters {
        chapter.title = first_heading(&chapter.blocks);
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
    fn a_text_without_headings_is_one_chapter() {
        assert_eq!(chapters(vec![paragraph("a"), paragraph("b")]).len(), 1);
        assert_eq!(
            chapters(vec![heading(1, "T"), paragraph("a"), heading(2, "Only one"), paragraph("b")]).len(),
            1
        );
        assert!(chapters(Vec::new()).is_empty());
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
