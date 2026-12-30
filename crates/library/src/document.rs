//! What is kept of a document.

use std::ops::Range;

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};

/// Names a document for as long as the library exists: the number of one that was removed
/// is not given to another.
pub type DocumentId = i64;

/// Makes an enum that is kept in the file, and told to others, as a word.
macro_rules! words {
    ($(#[$about:meta])* $name:ident { $($(#[$on:meta])* $variant:ident = $word:literal,)+ }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($(#[$on])* $variant,)+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $word,)+ }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
                self.as_str().to_sql(to)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($word => Ok(Self::$variant),)+
                    other => Err(FromSqlError::Other(format!("{other:?} is no {}", stringify!($name)).into())),
                }
            }
        }
    };
}

words! {
    /// What a document was made from.
    Kind {
        Pasted = "pasted",
        Web = "web",
        Epub = "epub",
        Pdf = "pdf",
        Word = "word",
        Markdown = "markdown",
        Text = "text",
    }
}

words! {
    /// Why a file or a page could not be read in. The table in docs/ux/flows.md, section 2, has
    /// most of them.
    FailureKind {
        /// A kind of file the app cannot read.
        UnknownFile = "unknown-file",
        /// An e-book that only opens in the programs of the shop it came from.
        CopyProtected = "copy-protected",
        /// A file that asks for a password before it can be read.
        Password = "password",
        /// More than the app takes on.
        TooLarge = "too-large",
        /// A PDF that is pictures of pages.
        PicturesOnly = "pictures-only",
        /// A page without an article on it: a login page, a paywall, a video.
        NoArticle = "no-article",
        /// The page could not be reached.
        PageUnreachable = "page-unreachable",
        /// Nothing in it that could be said aloud.
        NoWords = "no-words",
        Other = "other",
    }
}

/// Why an entry has nothing to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    /// For a report, not for the screen.
    pub detail: String,
}

words! {
    /// Which device something was added at. A link that came from a phone may lead to fewer
    /// places than one from this computer, also when it is tried again later.
    Device {
        Computer = "computer",
        Phone = "phone",
    }
}

/// Where to get a document again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The link, or the file's path.
    pub address: String,
    pub device: Device,
}

/// What is known of a document before it has been read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub title: String,
    pub kind: Kind,
    /// Where it is from, as a person would say it: a site or a file name.
    pub source: Option<String>,
    pub origin: Option<Origin>,
}

/// What reading a document in has found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Contents {
    /// A better title than the one it arrived with.
    pub title: Option<String>,
    /// What it turned out to be, where that is not what it arrived as.
    pub kind: Option<Kind>,
    /// A better name for where it is from than the one it arrived with.
    pub source: Option<String>,
    pub author: Option<String>,
    /// At least one. A text without chapters is one chapter without a title.
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: Option<String>,
    /// Plain text, a blank line between two paragraphs.
    pub text: String,
    /// Which of those paragraphs are headings, counted from 0, in their order.
    pub headings: Vec<usize>,
    /// A guess at how long it takes to say at normal speed.
    pub estimated_ms: u32,
}

/// Where in a document the listener is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// Counted from 0.
    pub chapter: usize,
    /// The sentence's number in the chapter, from 0, as sentences were cut when it was saved.
    pub sentence: usize,
    /// Where that sentence starts in the chapter's text, in bytes.
    pub offset: usize,
    /// How much of the chapter comes before it, as a guess at normal speed.
    pub before_ms: u32,
}

impl Place {
    /// Which of the chapter's sentences this is now, given where each of them is in the
    /// text. The offset decides and not the number: a later version of the app may cut the
    /// same text into other sentences.
    pub fn sentence_among(&self, sentences: &[Range<usize>]) -> usize {
        let started = sentences.partition_point(|sentence| sentence.start <= self.offset);
        match started.checked_sub(1) {
            None => 0,
            Some(last) if self.offset < sentences[last].end => last,
            // In the white space between two sentences.
            Some(_) if started < sentences.len() => started,
            // Past the end: this is not the text the place was saved in.
            Some(last) => self.sentence.min(last),
        }
    }
}

/// A document with its text, to be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: DocumentId,
    pub title: String,
    pub chapters: Vec<Chapter>,
    /// `None` when nothing of it has been heard, and when it has been heard to its end:
    /// both start at the beginning.
    pub place: Option<Place>,
}

/// A line of the library's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: DocumentId,
    pub title: String,
    pub kind: Kind,
    pub source: Option<String>,
    pub author: Option<String>,
    /// Milliseconds since 1970.
    pub added_at: i64,
    pub state: State,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Being read in: there is nothing to open yet.
    Reading,
    /// It could not be read in. It stays until it is removed or tried again.
    Failed(Failure),
    Ready {
        /// The whole of it at normal speed, a guess.
        estimated_ms: u64,
        progress: Progress,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    NotStarted,
    Started {
        /// At normal speed, a guess.
        left_ms: u64,
        /// Counted from 0, of `chapters`.
        chapter: usize,
        chapters: usize,
    },
    Finished,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(sentence: usize, offset: usize) -> Place {
        Place { chapter: 0, sentence, offset, before_ms: 0 }
    }

    #[test]
    fn a_place_is_found_again_when_the_sentences_are_as_they_were() {
        let sentences = [0..10, 11..20, 22..30];
        for (number, sentence) in sentences.iter().enumerate() {
            assert_eq!(at(number, sentence.start).sentence_among(&sentences), number);
        }
    }

    #[test]
    fn where_the_text_was_wins_over_the_number_when_sentences_are_cut_otherwise() {
        // Saved as the third of four; now the first two are one.
        assert_eq!(at(2, 22).sentence_among(&[0..20, 22..30, 31..40]), 1);
        // Saved as the second; what came before it is now cut in two.
        assert_eq!(at(1, 11).sentence_among(&[0..5, 6..10, 11..20]), 2);
        // The start of the saved sentence is now inside a longer one.
        assert_eq!(at(1, 11).sentence_among(&[0..20, 22..30]), 0);
    }

    #[test]
    fn a_place_between_two_sentences_is_the_one_after_it() {
        assert_eq!(at(0, 10).sentence_among(&[0..10, 12..20]), 1);
        assert_eq!(at(0, 0).sentence_among(&[2..10, 12..20]), 0);
    }

    #[test]
    fn a_place_past_the_text_falls_back_to_the_number_and_stays_inside() {
        assert_eq!(at(1, 900).sentence_among(&[0..10, 12..20, 21..30]), 1);
        assert_eq!(at(7, 900).sentence_among(&[0..10, 12..20]), 1);
        assert_eq!(at(7, 900).sentence_among(&[]), 0);
    }
}
