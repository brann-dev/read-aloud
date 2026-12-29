//! HTML and XHTML: what is read of a page, and which part of a web page is the article.

pub mod article;
pub mod blocks;
mod guard;

use dom_query::{Document, NodeRef};

use crate::IngestError;
use crate::limits::HTML_BYTES;

/// Where a document comes from, which decides a few rules in [`blocks`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Web,
    /// XHTML inside an e-book, or HTML inside a Markdown file.
    Book,
}

/// Parses a document, however broken, after [`guard`] has gone over it.
pub fn parse(source: &str, from: Source) -> Result<Document, IngestError> {
    if source.len() > HTML_BYTES {
        return Err(IngestError::TooLarge(format!("an HTML document of {} bytes", source.len())));
    }
    Ok(Document::from(guard::make_safe(source, from == Source::Book)?))
}

/// The element's name, in small letters; empty for text.
fn name(node: &NodeRef) -> String {
    node.node_name().map(|name| name.to_ascii_lowercase()).unwrap_or_default()
}

/// The words of an attribute that holds a list, such as `class`, in small letters.
fn tokens(node: &NodeRef, attribute: &str) -> Vec<String> {
    node.attr(attribute)
        .map(|value| value.split_whitespace().map(str::to_ascii_lowercase).collect())
        .unwrap_or_default()
}
