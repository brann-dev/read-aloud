//! Files and web pages in, text fit for reading aloud out.
//!
//! [`from_path`] and [`from_bytes`] take a file, [`from_html`] a page someone has, and
//! [`from_link`] an address. All of them give a [`Document`]: chapters of headings and
//! paragraphs, each a plain string without markup, line breaks or page furniture, ready for
//! `readaloud_core::text::Passage`. Which kind a file is, its content says first and its name
//! second.
//!
//! What is left alone is how things are spoken: numbers, abbreviations and addresses come out
//! as they were written.
//!
//! Files come from anywhere. What is read of one is bounded (`limits.rs`), nothing in one is
//! fetched, expanded or written to disk, and this crate never uses the network but in
//! [`from_link`].

mod archive;
mod clean;
mod decode;
mod docx;
mod epub;
mod fetch;
mod html;
mod kind;
mod limits;
mod lines;
mod markdown;
mod outline;
mod pdf;
mod text;
mod xml;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

pub use fetch::Reach;
use kind::Format;
pub use kind::title_from;

/// A text to be read aloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// What the document calls itself, or the file's name when it does not.
    pub title: String,
    pub author: Option<String>,
    /// The language the document says it is in, as a code such as `en` or `en-GB`.
    pub language: Option<String>,
    /// The name of the site a web page is from, or its address without `www.`.
    pub site: Option<String>,
    pub kind: Kind,
    /// Never empty, and no chapter is.
    pub chapters: Vec<Chapter>,
}

/// A part of a document. A text without chapters is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// A name for a list of chapters. It is not read aloud from here: when the text has a
    /// heading, that is in `blocks`.
    pub title: Option<String>,
    pub blocks: Vec<Block>,
}

/// One heading or paragraph, on one line and with at least one letter or digit in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(String),
    Paragraph(String),
}

impl Block {
    pub fn text(&self) -> &str {
        match self {
            Self::Heading(text) | Self::Paragraph(text) => text,
        }
    }
}

impl Chapter {
    /// The blocks with a blank line between them, as `Passage::from_plain_text` takes them.
    pub fn text(&self) -> String {
        self.blocks.iter().map(Block::text).collect::<Vec<_>>().join("\n\n")
    }
}

/// What a document was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Markdown,
    Epub,
    Web,
    Word,
    Pdf,
}

/// Why there is nothing to read. The screens choose the words for each case; the detail is
/// for a report.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IngestError {
    #[error("this kind of file cannot be read: {0}")]
    Unsupported(String),
    /// Only the programs of the shop it came from can open it.
    #[error("the file is copy-protected: {0}")]
    Protected(String),
    #[error("the file asks for a password: {0}")]
    Password(String),
    #[error("the PDF has no text in it, only pictures of pages: {0}")]
    OnlyPictures(String),
    #[error("no article was found on the page: {0}")]
    NoArticle(String),
    #[error("the page could not be reached: {0}")]
    Unreachable(String),
    #[error("there are no words in it")]
    Empty,
    #[error("the file is damaged or could not be opened: {0}")]
    Damaged(String),
    #[error("it is too large to take on: {0}")]
    TooLarge(String),
}

/// Reads a file.
pub fn from_path(path: &Path) -> Result<Document, IngestError> {
    use std::io::Read;

    let failed = |error: std::io::Error| IngestError::Damaged(format!("{}: {error}", path.display()));
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(failed)?;
    file.take(limits::FILE_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(failed)?;
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    from_bytes(bytes, &name)
}

/// Reads a file that is already in memory. `name` is its file name, for its title when it
/// has none of its own and for telling Markdown from plain text.
pub fn from_bytes(mut bytes: Vec<u8>, name: &str) -> Result<Document, IngestError> {
    if bytes.len() > limits::FILE_BYTES {
        return Err(IngestError::TooLarge(format!("a file of {} bytes", bytes.len())));
    }
    let title = kind::title_from(name);
    let format = kind::of(&mut bytes, name)?;
    guarded(|| match format {
        Format::Pdf => pdf::read(bytes, title),
        Format::Epub(archive) => epub::read(*archive, title),
        Format::Word(archive) => docx::read(*archive, title),
        Format::Html(html) => {
            let mut document = match html::article::read(&html, None) {
                Err(IngestError::NoArticle(_)) => html::article::read_whole_page(&html)?,
                other => other?,
            };
            if !clean::has_words(&document.title) {
                document.title = title;
            }
            Ok(document)
        }
        Format::Markdown(source) => markdown::read(&source, title),
        Format::Text(source) => Ok(Document {
            title,
            author: None,
            language: None,
            site: None,
            kind: Kind::Text,
            chapters: outline::chapters(text::read(&source)),
        }),
    })
}

/// Finds the article on a page. `address` is where the page is from; it names the site when
/// the page does not.
pub fn from_html(html: &str, address: &str) -> Result<Document, IngestError> {
    let address = url::Url::parse(address).ok();
    guarded(|| html::article::read(html, address.as_ref()))
}

/// Fetches an `http` or `https` address and reads what is there: the article of a page, or a
/// file of a kind [`from_bytes`] reads. `reach` says which computers it may connect to.
///
/// Blocks until the answer is there or has taken too long, which is under a minute.
pub fn from_link(address: &str, reach: Reach) -> Result<Document, IngestError> {
    let answer = fetch::fetch(address, reach)?;
    match kind::of_answer(&answer) {
        Some(html) => guarded(|| html::article::read(&html, Some(&answer.address))),
        None => {
            from_bytes(answer.body, answer.address.path_segments().and_then(Iterator::last).unwrap_or(""))
        }
    }
}

/// Where a link leads, as a person would say it, for as long as its page has not been read:
/// the address without `www.`. `None` for what is no link.
pub fn site_of(address: &str) -> Option<String> {
    html::article::host(url::Url::parse(address.trim()).ok().as_ref())
}

/// Runs a reader. The parsers under it are other people's and the file may have been made
/// to break them: a panic in one is a damaged file, not the end of the app.
fn guarded(read: impl FnOnce() -> Result<Document, IngestError>) -> Result<Document, IngestError> {
    let mut document = catch_unwind(AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err(IngestError::Damaged("a parser gave up on it".to_string())))?;
    for chapter in &mut document.chapters {
        chapter.blocks.retain(|block| clean::has_words(block.text()));
    }
    document.chapters.retain(|chapter| !chapter.blocks.is_empty());
    if document.chapters.is_empty() { Err(IngestError::Empty) } else { Ok(document) }
}

/// A language code as documents write it (`en`, `en-GB`, `en_US`), or `None` for anything
/// else that stands in its place.
fn language(stated: &str) -> Option<String> {
    let code = stated.trim().replace('_', "-");
    let mut parts = code.split('-');
    let first = parts.next()?;
    let fits = (2..=3).contains(&first.len())
        && first.bytes().all(|byte| byte.is_ascii_alphabetic())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
        });
    (fits && !matches!(first.to_ascii_lowercase().as_str(), "und" | "zxx")).then_some(code)
}
