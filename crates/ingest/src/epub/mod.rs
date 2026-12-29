//! E-books, EPUB 2 and 3.
//!
//! The order of reading is the book's own (its spine), the chapters are those of its table of
//! contents. Left out is what the book itself calls something other than text to read:
//! cover, title page, copyright page, contents, lists of figures, index, notes. It says so in
//! four places (EPUB 3's landmarks, EPUB 2's guide, `epub:type` in a document, and the label
//! in the table of contents), and any of them is believed. If nothing is left then, the book
//! was wrong about itself and is read whole.

mod contents;
mod package;

use std::collections::{HashMap, HashSet};

use contents::{Contents, Entry};
use package::Package;
use percent_encoding::percent_decode_str;

use crate::archive::Archive;
use crate::html::{self, Source, blocks};
use crate::outline::{Piece, first_heading};
use crate::{Block, Chapter, Document, IngestError, Kind, clean, language};

pub fn read(mut archive: Archive, file_title: String) -> Result<Document, IngestError> {
    let package = package::read(&mut archive)?;
    let locked = locked_entries(&mut archive)?;
    let contents = contents::read(&mut archive, &package)?;
    let mut book = Book { archive, package, contents, locked, read: HashMap::new() };
    let mut chapters = book.chapters(true)?;
    if chapters.is_empty() {
        chapters = book.chapters(false)?;
    }
    let package = book.package;
    Ok(Document {
        title: package.title.unwrap_or(file_title),
        author: (!package.authors.is_empty()).then(|| package.authors.join(", ")),
        language: package.language.as_deref().and_then(language),
        site: None,
        kind: Kind::Epub,
        chapters,
    })
}

struct Book {
    archive: Archive,
    package: Package,
    contents: Contents,
    /// Entries that are encrypted, and not only fonts made unusable elsewhere.
    locked: HashSet<String>,
    /// What was read, so that a second round does not unpack it again.
    read: HashMap<String, Option<Page>>,
}

/// One document of the book.
#[derive(Clone)]
struct Page {
    pieces: Vec<Piece>,
    places: HashMap<String, usize>,
    /// The document says about itself that it is not text to read.
    is_apparatus: bool,
}

impl Book {
    /// The chapters, without the parts that are not for reading when `leave_out` is set.
    fn chapters(&mut self, leave_out: bool) -> Result<Vec<Chapter>, IngestError> {
        let mut chapters: Vec<Chapter> = Vec::new();
        let mut done = HashSet::new();
        for path in self.package.spine.clone() {
            if !done.insert(path.clone()) || (leave_out && self.contents.left_out.contains(&path)) {
                continue;
            }
            let Some(page) = self.page(&path)? else { continue };
            if leave_out && page.is_apparatus {
                continue;
            }
            let starts = self.starts(&path, &page);
            let whole_file = [(0, None)];
            let starts: Vec<(usize, Option<&Entry>)> = if starts.is_empty() {
                // A book without a table of contents: a chapter to a document.
                if self.contents.entries.is_empty() || chapters.is_empty() {
                    chapters.push(Chapter { title: None, blocks: Vec::new() });
                }
                whole_file.to_vec()
            } else {
                let before = (starts[0].0 > 0).then_some((0, None));
                before.into_iter().chain(starts.into_iter().map(|(at, entry)| (at, Some(entry)))).collect()
            };
            for (number, (from, entry)) in starts.iter().enumerate() {
                let to = starts.get(number + 1).map_or(page.pieces.len(), |next| next.0);
                if let Some(entry) = entry {
                    if leave_out && contents::is_not_for_reading(&entry.label) {
                        continue;
                    }
                    chapters.push(Chapter { title: Some(entry.label.clone()), blocks: Vec::new() });
                } else if chapters.is_empty() {
                    chapters.push(Chapter { title: None, blocks: Vec::new() });
                }
                if let Some(chapter) = chapters.last_mut() {
                    chapter.blocks.extend(page.pieces[*from..to].iter().cloned().map(Block::from));
                }
            }
        }
        chapters.retain(|chapter| !chapter.blocks.is_empty());
        for chapter in &mut chapters {
            if chapter.title.is_none() {
                chapter.title = first_heading(&chapter.blocks);
            }
        }
        Ok(chapters)
    }

    /// Where the table of contents says that chapters begin in a document, in its order.
    fn starts(&self, path: &str, page: &Page) -> Vec<(usize, &Entry)> {
        let mut starts: Vec<(usize, &Entry)> = Vec::new();
        for entry in self.contents.entries.iter().filter(|entry| entry.path == path) {
            let place = entry.fragment.as_ref().and_then(|id| page.places.get(id)).copied().unwrap_or(0);
            if place < page.pieces.len() && !starts.iter().any(|(taken, _)| *taken == place) {
                starts.push((place, entry));
            }
        }
        starts.sort_by_key(|(place, _)| *place);
        starts
    }

    fn page(&mut self, path: &str) -> Result<Option<Page>, IngestError> {
        if let Some(page) = self.read.get(path) {
            return Ok(page.clone());
        }
        if self.locked.contains(&path.to_lowercase()) {
            return Err(IngestError::Protected(format!("{path} is encrypted")));
        }
        let page = match self.archive.text(path)? {
            Some(source) => {
                let ids = self.contents.entries.iter().filter(|entry| entry.path == path);
                let ids = ids.filter_map(|entry| entry.fragment.clone()).collect();
                let document = html::parse(&source, Source::Book)?;
                let read = blocks::read(&document.root(), Source::Book, &ids);
                Some(Page {
                    pieces: read.pieces,
                    places: read.places,
                    is_apparatus: calls_itself_apparatus(&document),
                })
            }
            None if self.archive.has(path) && self.is_sold_with_a_lock() => {
                return Err(IngestError::Protected(format!(
                    "{path} is not text, and the book has a licence file"
                )));
            }
            None => None,
        };
        self.read.insert(path.to_string(), page.clone());
        Ok(page)
    }

    fn is_sold_with_a_lock(&self) -> bool {
        ["META-INF/rights.xml", "META-INF/license.lcpl", "META-INF/sinf.xml"]
            .iter()
            .any(|file| self.archive.has(file))
    }
}

/// What `<body epub:type="...">`, or the one section in it, says the document is.
fn calls_itself_apparatus(document: &dom_query::Document) -> bool {
    let Some(body) = document.body() else { return false };
    let mut parts = vec![body];
    if let [only] = body.element_children().as_slice() {
        parts.push(*only);
    }
    parts.iter().any(|part| {
        let types = part.attr("epub:type").unwrap_or_default().to_ascii_lowercase();
        let role = part.attr("role").unwrap_or_default().to_ascii_lowercase();
        types.split_whitespace().any(blocks::is_apparatus)
            || role.strip_prefix("doc-").is_some_and(blocks::is_apparatus)
    })
}

/// The entries that a shop has encrypted. Fonts are often scrambled so that they cannot be
/// used outside the book, by one of two known ways: that is not a lock on the text.
fn locked_entries(archive: &mut Archive) -> Result<HashSet<String>, IngestError> {
    use crate::xml::{Token, Xml};

    const SCRAMBLED_FONTS: [&str; 2] =
        ["http://www.idpf.org/2008/embedding", "http://ns.adobe.com/pdf/enc#RC"];
    let mut locked = HashSet::new();
    let Some(source) = archive.text("META-INF/encryption.xml")? else { return Ok(locked) };
    let mut xml = Xml::new(&source, "META-INF/encryption.xml");
    let mut is_font = false;
    // Inside the description of the key that a key was locked with, methods are the key's.
    let mut in_key = 0;
    while let Some(token) = xml.next()? {
        match token {
            Token::Start(tag) => match tag.name.as_str() {
                "KeyInfo" => in_key += 1,
                "EncryptedData" => is_font = false,
                "EncryptionMethod" if in_key == 0 => {
                    is_font =
                        tag.attribute("Algorithm").is_some_and(|way| SCRAMBLED_FONTS.contains(&way.as_str()));
                }
                "CipherReference" if !is_font => {
                    if let Some((path, _)) = tag.attribute("URI").and_then(|uri| resolve("", &uri)) {
                        locked.insert(path.to_lowercase());
                    }
                }
                _ => {}
            },
            Token::End(name) if name == "KeyInfo" => in_key -= 1,
            _ => {}
        }
    }
    Ok(locked)
}

/// The entry and the place in it that a link means, seen from the entry `from`. `None` for a
/// link that leaves the book.
fn resolve(from: &str, link: &str) -> Option<(String, Option<String>)> {
    if link.contains("://") || link.starts_with("mailto:") || link.starts_with("data:") {
        return None;
    }
    let (path, fragment) =
        link.split_once('#').map_or((link, None), |(path, fragment)| (path, Some(fragment)));
    let decode = |text: &str| percent_decode_str(text).decode_utf8_lossy().into_owned();
    let fragment = fragment.filter(|fragment| !fragment.is_empty()).map(decode);
    if path.is_empty() {
        return Some((from.to_string(), fragment));
    }
    let path = decode(path);
    let mut parts: Vec<&str> = if path.starts_with('/') { Vec::new() } else { from.split('/').collect() };
    // The last part of `from` is the file itself.
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    Some((parts.join("/"), fragment))
}

fn tidied(text: &str) -> Option<String> {
    Some(clean::tidy(text)).filter(|text| clean::has_words(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_followed_from_where_it_stands() {
        let path = |from, link| resolve(from, link).map(|(path, _)| path);
        assert_eq!(path("OEBPS/toc/nav.xhtml", "../text/one.xhtml").as_deref(), Some("OEBPS/text/one.xhtml"));
        assert_eq!(path("OEBPS/content.opf", "a%20b.xhtml").as_deref(), Some("OEBPS/a b.xhtml"));
        assert_eq!(path("content.opf", "../../../etc/passwd").as_deref(), Some("etc/passwd"));
        assert_eq!(path("OEBPS/a", "https://example.org/"), None);
        assert_eq!(resolve("a/b.xhtml", "#c"), Some(("a/b.xhtml".into(), Some("c".into()))));
        assert_eq!(resolve("a/b.xhtml", "d.xhtml#"), Some(("a/d.xhtml".into(), None)));
    }
}
