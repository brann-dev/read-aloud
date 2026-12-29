//! The table of contents: EPUB 3's navigation document, or EPUB 2's NCX.

use std::collections::{HashMap, HashSet};

use super::package::{Package, Part};
use super::{resolve, tidied};
use crate::IngestError;
use crate::archive::Archive;
use crate::html::blocks::is_apparatus;
use crate::html::{self, Source};
use crate::xml::{Token, Xml};

#[derive(Debug, Default)]
pub struct Contents {
    /// The entries that begin a chapter, by the document they lead to, in the table's order.
    pub entries: HashMap<String, Vec<Entry>>,
    /// Whole documents that the book says are not text to read.
    pub left_out: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    pub path: String,
    pub fragment: Option<String>,
    /// How deep it stands in the table, from 1.
    depth: usize,
}

pub fn read(archive: &mut Archive, package: &Package) -> Result<Contents, IngestError> {
    let mut contents = Contents::default();
    let mut entries = Vec::new();
    let mut landmarks = Vec::new();
    if let Some(path) = &package.nav
        && let Some(source) = archive.text(path)?
    {
        (entries, landmarks) = from_nav(&source, path)?;
    }
    if entries.is_empty()
        && let Some(path) = &package.ncx
        && let Some(source) = archive.text(path)?
    {
        entries = from_ncx(&source, path)?;
    }
    for entry in without_sections(entries) {
        contents.entries.entry(entry.path.clone()).or_default().push(entry);
    }
    contents.left_out = package
        .guide
        .iter()
        .cloned()
        .chain(landmarks)
        .filter(|part| is_apparatus(&part.kind))
        .map(|part| part.path)
        .collect();
    Ok(contents)
}

/// The entries of the table of contents, and what the landmarks say whole documents are.
fn from_nav(source: &str, path: &str) -> Result<(Vec<Entry>, Vec<Part>), IngestError> {
    let page = html::parse(source, Source::Book)?;
    let mut entries = Vec::new();
    let mut landmarks = Vec::new();
    for nav in page.select("nav").nodes() {
        let kind = nav.attr("epub:type").unwrap_or_default().to_ascii_lowercase();
        let role = nav.attr("role").unwrap_or_default().to_ascii_lowercase();
        for link in nav.descendants().iter().filter(|node| node.has_name("a")) {
            let Some((path, fragment)) = link.attr("href").and_then(|href| resolve(path, &href)) else {
                continue;
            };
            if kind.split_whitespace().any(|kind| kind == "landmarks") {
                let kinds = link.attr("epub:type").unwrap_or_default().to_ascii_lowercase();
                if fragment.is_none() {
                    landmarks.extend(
                        kinds
                            .split_whitespace()
                            .map(|kind| Part { kind: kind.to_string(), path: path.clone() }),
                    );
                }
            } else if kind.split_whitespace().any(|kind| kind == "toc") || role == "doc-toc" {
                let depth = link
                    .ancestors_it(None)
                    .take_while(|node| node.id != nav.id)
                    .filter(|node| node.has_name("ol"))
                    .count();
                entries.extend(tidied(&without_note_marks(&link.text())).map(|label| Entry {
                    label,
                    path,
                    fragment,
                    depth,
                }));
            }
        }
    }
    Ok((entries, landmarks))
}

fn from_ncx(source: &str, path: &str) -> Result<Vec<Entry>, IngestError> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut depth = 0;
    let mut label = String::new();
    let mut in_label = false;
    let mut xml = Xml::new(source, path);
    while let Some(token) = xml.next()? {
        match token {
            Token::Start(tag) => match tag.name.as_str() {
                "navPoint" => {
                    depth += 1;
                    label.clear();
                }
                "navLabel" => in_label = true,
                "content" if depth > 0 => {
                    let target = tag.attribute("src").and_then(|link| resolve(path, &link));
                    if let (Some((path, fragment)), Some(label)) =
                        (target, tidied(&without_note_marks(&label)))
                    {
                        entries.push(Entry { label, path, fragment, depth });
                    }
                }
                _ => {}
            },
            Token::Text(text) if in_label => label.push_str(&text),
            Token::End(name) => match name.as_str() {
                "navPoint" => depth = depth.saturating_sub(1),
                "navLabel" => in_label = false,
                _ => {}
            },
            Token::Text(_) => {}
        }
    }
    Ok(entries)
}

/// The label without the marks of footnotes that the heading it was made from had: `[12]`.
fn without_note_marks(label: &str) -> String {
    let mut parts = label.split('[');
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        match part.split_once(']') {
            Some((number, rest))
                if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                out.push_str(rest);
            }
            _ => {
                out.push('[');
                out.push_str(part);
            }
        }
    }
    out
}

/// Takes out the entries that are sections inside a chapter: those that stand under an entry
/// for the whole document they are in, and any that stand deeper than a chapter does. In a
/// book of parts and chapters both stay.
fn without_sections(entries: Vec<Entry>) -> Vec<Entry> {
    const DEEPEST: usize = 6;
    let mut above: Vec<Entry> = Vec::new();
    entries
        .into_iter()
        .filter(|entry| entry.depth <= DEEPEST)
        .filter(|entry| {
            above.retain(|other| other.depth < entry.depth);
            let is_section = above.iter().any(|other| other.fragment.is_none() && other.path == entry.path);
            above.push(entry.clone());
            !is_section
        })
        .collect()
}

/// True for the label of a part that is not text to read: many books say it only here.
pub fn is_not_for_reading(label: &str) -> bool {
    let label = label.to_lowercase();
    matches!(
        label.trim_matches(|sign: char| !sign.is_alphanumeric()),
        "cover"
            | "cover page"
            | "title page"
            | "titlepage"
            | "half title"
            | "half title page"
            | "half-title page"
            | "copyright"
            | "copyright page"
            | "copyright notice"
            | "contents"
            | "table of contents"
            | "toc"
            | "list of figures"
            | "list of illustrations"
            | "list of tables"
            | "list of maps"
            | "illustrations"
            | "index"
            | "notes"
            | "footnotes"
            | "endnotes"
            | "imprint"
            | "colophon"
            | "uncopyright"
            | "landmarks"
            | "the full project gutenberg license"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(entries: &[Entry]) -> Vec<(&str, &str, Option<&str>)> {
        entries
            .iter()
            .map(|entry| (entry.label.as_str(), entry.path.as_str(), entry.fragment.as_deref()))
            .collect()
    }

    #[test]
    fn the_navigation_document_gives_chapters_and_landmarks() {
        let nav = "<html><body><nav epub:type=\"toc\"><h1>Contents</h1><ol><li><a href=\"one.xhtml\">One &amp; <i>only</i></a><ol><li><a href=\"one.xhtml#s1\">A section</a></li></ol></li>\
            <li><span>Part Two</span><ol><li><a href=\"two.xhtml#c2\">Two</a></li></ol></li></ol></nav>\
            <nav epub:type=\"landmarks\" hidden=\"\"><ol><li><a epub:type=\"cover\" href=\"cover.xhtml\">Cover</a></li><li><a epub:type=\"toc\" href=\"one.xhtml#toc\">Contents</a></li></ol></nav></body></html>";
        let (entries, landmarks) = from_nav(nav, "text/nav.xhtml").expect("small");
        assert_eq!(
            short(&without_sections(entries)),
            [("One & only", "text/one.xhtml", None), ("Two", "text/two.xhtml", Some("c2"))]
        );
        assert_eq!(
            landmarks,
            [Part { kind: "cover".into(), path: "text/cover.xhtml".into() }],
            "a place in a page is not the page"
        );
    }

    #[test]
    fn the_ncx_gives_chapters_of_parts_too() {
        let ncx = "<ncx><docTitle><text>The Lamp</text></docTitle><navMap><navPoint><navLabel><text>Part One</text></navLabel><content src=\"a.html#p1\"/>\
            <navPoint><navLabel><text>Chapter 1</text></navLabel><content src=\"a.html#c1\"/></navPoint></navPoint>\
            <navPoint><navLabel><text>Chapter 2</text></navLabel><content src=\"b.html\"/></navPoint></navMap></ncx>";
        let entries = from_ncx(ncx, "toc.ncx").expect("well formed");
        assert_eq!(
            short(&without_sections(entries)),
            [
                ("Part One", "a.html", Some("p1")),
                ("Chapter 1", "a.html", Some("c1")),
                ("Chapter 2", "b.html", None)
            ]
        );
    }

    #[test]
    fn a_label_loses_the_mark_of_a_footnote() {
        assert_eq!(without_note_marks("CHAPTER II.[1] THE [OLD] LAMP[12"), "CHAPTER II. THE [OLD] LAMP[12");
    }

    #[test]
    fn a_label_can_say_that_a_part_is_not_for_reading() {
        assert!(is_not_for_reading("Table of Contents"));
        assert!(is_not_for_reading("[Copyright]"));
        assert!(!is_not_for_reading("The Cover of Night"));
    }
}
