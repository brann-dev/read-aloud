//! The package document (OPF): what the book is called, and which documents it is read in.

use std::collections::HashMap;

use super::{resolve, tidied};
use crate::IngestError;
use crate::archive::Archive;
use crate::xml::{Token, Xml};

/// What the package document says.
#[derive(Debug, Default)]
pub struct Package {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub language: Option<String>,
    /// The documents in the order of reading, without the one that holds the contents.
    pub spine: Vec<String>,
    /// The document with the table of contents, in EPUB 3.
    pub nav: Option<String>,
    /// The file with the table of contents, in EPUB 2.
    pub ncx: Option<String>,
    /// EPUB 2's guide: what kind of page is where. Only whole documents.
    pub guide: Vec<Part>,
}

/// A document that the book says is of some kind: `cover`, `toc`, `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: String,
    pub path: String,
}

#[derive(Debug)]
struct Item {
    path: String,
    kind: String,
    is_nav: bool,
}

/// One author, until it is known what they did.
#[derive(Debug, Default)]
struct Creator {
    id: Option<String>,
    role: Option<String>,
    name: String,
}

pub fn read(archive: &mut Archive) -> Result<Package, IngestError> {
    let path = package_path(archive)?;
    let source =
        archive.text(&path)?.ok_or_else(|| IngestError::Damaged(format!("the e-book has no {path}")))?;
    parse(&source, &path)
}

/// The place of the package document, which `META-INF/container.xml` names.
fn package_path(archive: &mut Archive) -> Result<String, IngestError> {
    if let Some(source) = archive.text("META-INF/container.xml")? {
        let mut xml = Xml::new(&source, "META-INF/container.xml");
        while let Some(token) = xml.next()? {
            if let Token::Start(tag) = token
                && tag.name == "rootfile"
                && let Some((path, _)) = tag.attribute("full-path").and_then(|path| resolve("", &path))
                && archive.has(&path)
            {
                return Ok(path);
            }
        }
    }
    let mut found: Vec<&str> = archive.names().filter(|name| name.ends_with(".opf")).collect();
    found.sort_unstable();
    found
        .first()
        .map(|name| name.to_string())
        .ok_or_else(|| IngestError::Damaged("the e-book has no package document".into()))
}

fn parse(source: &str, path: &str) -> Result<Package, IngestError> {
    let mut package = Package::default();
    let mut items: HashMap<String, Item> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut ncx_id = None;
    let mut creators: Vec<Creator> = Vec::new();
    let mut roles: HashMap<String, String> = HashMap::new();
    let mut refined_role: Option<String> = None;
    let mut text = String::new();
    let mut xml = Xml::new(source, path);
    while let Some(token) = xml.next()? {
        match token {
            Token::Text(more) => text.push_str(&more),
            Token::Start(tag) => {
                text.clear();
                match tag.name.as_str() {
                    "creator" => creators.push(Creator {
                        id: tag.attribute("id"),
                        role: tag.attribute("role"),
                        name: String::new(),
                    }),
                    "meta" => {
                        refined_role = (tag.attribute("property").as_deref() == Some("role"))
                            .then(|| tag.attribute("refines"))
                            .flatten()
                            .map(|id| id.trim_start_matches('#').to_string());
                    }
                    "item" => {
                        let found = tag.attribute("href").and_then(|href| resolve(path, &href));
                        if let (Some(id), Some((path, _))) = (tag.attribute("id"), found) {
                            let properties = tag.attribute("properties").unwrap_or_default();
                            let is_nav = properties.split_whitespace().any(|property| property == "nav");
                            let kind = tag.attribute("media-type").unwrap_or_default().to_ascii_lowercase();
                            items.insert(id, Item { path, kind, is_nav });
                        }
                    }
                    "spine" => ncx_id = tag.attribute("toc"),
                    // `linear="no"` is for pages beside the text, such as an answer or a note.
                    "itemref" if tag.attribute("linear").as_deref() != Some("no") => {
                        order.extend(tag.attribute("idref"))
                    }
                    "reference" => {
                        let target = tag.attribute("href").and_then(|href| resolve(path, &href));
                        if let (Some(kind), Some((path, None))) = (tag.attribute("type"), target) {
                            package.guide.push(Part { kind: kind.to_ascii_lowercase(), path });
                        }
                    }
                    _ => {}
                }
            }
            Token::End(name) => {
                match name.as_str() {
                    "title" if package.title.is_none() => package.title = tidied(&text),
                    "language" if package.language.is_none() => package.language = tidied(&text),
                    "creator" => {
                        if let Some(creator) = creators.last_mut() {
                            creator.name = std::mem::take(&mut text);
                        }
                    }
                    "meta" => {
                        if let Some(id) = refined_role.take() {
                            roles.insert(id, text.trim().to_string());
                        }
                    }
                    _ => {}
                }
                text.clear();
            }
        }
    }
    // A bound for a list without end; no title page names more.
    for creator in creators.into_iter().take(50) {
        let refined = creator.id.as_ref().and_then(|id| roles.get(id)).cloned();
        let role = creator.role.or(refined);
        // Translators and illustrators are named here too, each with what they did.
        if role.is_none_or(|role| role == "aut")
            && let Some(name) = tidied(&creator.name)
            && !package.authors.contains(&name)
        {
            package.authors.push(name);
        }
    }
    package.nav = items.values().find(|item| item.is_nav).map(|item| item.path.clone());
    package.ncx = ncx_id
        .and_then(|id| items.get(&id))
        .or_else(|| items.values().find(|item| item.kind == "application/x-dtbncx+xml"))
        .map(|item| item.path.clone());
    package.spine = order
        .iter()
        .filter_map(|id| items.get(id))
        .filter(|item| {
            !item.is_nav && (item.kind.contains("html") || item.path.to_lowercase().ends_with("html"))
        })
        .map(|item| item.path.clone())
        .collect();
    if package.spine.is_empty() {
        return Err(IngestError::Damaged(format!("{path} names no documents to read")));
    }
    Ok(package)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_book_says_about_itself_is_read_in_both_editions() {
        let two = "<package xmlns:opf='o'><metadata><dc:title> The  Lamp </dc:title><dc:creator opf:role='aut'>A. Keeper</dc:creator>\
            <dc:creator opf:role='trl'>B. Other</dc:creator><dc:language>en-GB</dc:language></metadata>\
            <manifest><item id='a' href='a.html' media-type='application/xhtml+xml'/><item id='n' href='toc.ncx' media-type='application/x-dtbncx+xml'/></manifest>\
            <spine toc='n'><itemref idref='a'/><itemref idref='a' linear='no'/></spine>\
            <guide><reference type='Cover' href='a.html'/><reference type='text' href='a.html#x'/></guide></package>";
        let package = parse(two, "OEBPS/content.opf").expect("well formed");
        assert_eq!(package.title.as_deref(), Some("The Lamp"));
        assert_eq!(package.authors, ["A. Keeper"]);
        assert_eq!(package.language.as_deref(), Some("en-GB"));
        assert_eq!(package.spine, ["OEBPS/a.html"]);
        assert_eq!(package.ncx.as_deref(), Some("OEBPS/toc.ncx"));
        assert_eq!(package.guide, [Part { kind: "cover".into(), path: "OEBPS/a.html".into() }]);

        let three = "<package><metadata><dc:creator id='c1'>A. Keeper</dc:creator><dc:creator id='c2'>B. Other</dc:creator>\
            <meta refines='#c1' property='role' scheme='marc:relators'>aut</meta><meta refines='#c2' property='role'>ill</meta></metadata>\
            <manifest><item id='nav' properties='nav' href='nav.xhtml' media-type='application/xhtml+xml'/><item id='a' href='a.xhtml' media-type='application/xhtml+xml'/></manifest>\
            <spine><itemref idref='nav'/><itemref idref='a'/></spine></package>";
        let package = parse(three, "content.opf").expect("well formed");
        assert_eq!(package.authors, ["A. Keeper"]);
        assert_eq!(package.nav.as_deref(), Some("nav.xhtml"));
        assert_eq!(package.spine, ["a.xhtml"], "the contents are not a chapter");
    }
}
