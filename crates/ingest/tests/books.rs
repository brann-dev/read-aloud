//! E-books as files, made here.

mod common;

use common::{script, titles, zipped};
use readaloud_ingest::{Document, IngestError, Kind, from_bytes};

const CONTAINER: &str = r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
    <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;

/// An XHTML document. `body` is what `<body` goes on with.
fn page(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
        <head><title/><style>p {{ color: red }}</style></head><body{body}</body></html>"#
    )
}

/// A book of these documents, read in this order. `more` are entries besides them: the
/// table of contents, the encryption list.
fn book(manifest: &str, guide: &str, pages: &[(&str, String)], more: &[(&str, &str)]) -> Vec<u8> {
    let items: String = pages
        .iter()
        .map(|(name, _)| {
            format!(r#"<item id="{name}" href="text/{name}" media-type="application/xhtml+xml"/>"#)
        })
        .collect();
    let spine: String = pages.iter().map(|(name, _)| format!(r#"<itemref idref="{name}"/>"#)).collect();
    let package = format!(
        r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
        <dc:title>The Keeper&#8217;s Lamp</dc:title><dc:creator>A. Keeper</dc:creator><dc:creator>B. Mate</dc:creator><dc:language>en-GB</dc:language></metadata>
        <manifest>{items}{manifest}<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/></manifest><spine toc="ncx">{spine}</spine><guide>{guide}</guide></package>"#
    );
    let paths: Vec<String> = pages.iter().map(|(name, _)| format!("OEBPS/text/{name}")).collect();
    let mut entries = vec![
        ("mimetype", "application/epub+zip"),
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &package),
    ];
    entries.extend(paths.iter().map(String::as_str).zip(pages.iter().map(|(_, content)| content.as_str())));
    entries.extend(more);
    zipped(&entries)
}

fn read(bytes: Vec<u8>) -> Document {
    from_bytes(bytes, "keeper.epub").expect("a readable book")
}

const NAV_ITEM: &str =
    r#"<item id="nav" properties="nav" href="nav.xhtml" media-type="application/xhtml+xml"/>"#;

#[test]
fn a_book_of_the_newer_kind_is_read_chapter_by_chapter() {
    let nav = page(
        r#"><nav epub:type="toc"><ol><li><a href="text/one.xhtml">One: The Lamp</a><ol><li><a href="text/one.xhtml#s">A section</a></li></ol></li>
        <li><a href="text/two.xhtml">Two</a></li></ol></nav>
        <nav epub:type="landmarks"><ol><li><a epub:type="copyright-page" href="text/rights.xhtml">Rights</a></li></ol></nav>"#,
    );
    let pages = [
        ("cover.xhtml", page(r#" epub:type="cover"><p>A picture of the cover</p>"#)),
        ("title.xhtml", page(r#"><section epub:type="titlepage"><h1>The Keeper's Lamp</h1></section>"#)),
        ("rights.xhtml", page("><p>All rights kept.</p>")),
        ("dedication.xhtml", page("><p>For the sea.</p>")),
        (
            "one.xhtml",
            page(
                r##"><a id="top"/><h2>One</h2><p>The lamp<a epub:type="noteref" href="#n1">1</a> was lit<sup>2</sup>
                at dusk<span epub:type="pagebreak" title="12"/>.</p><h3 id="s">A section</h3><p>And it burned.</p>
                <aside epub:type="footnote" id="n1"><p>1. An oil lamp.</p></aside>"##,
            ),
        ),
        ("one-b.xhtml", page("><p>Still the first chapter.</p><img src=\"x.png\" alt=\"A tower\"/>")),
        ("two.xhtml", page("><p>The second.</p>")),
        ("notes.xhtml", page(r#"><section epub:type="endnotes"><p>2. At eight.</p></section>"#)),
    ];
    let document = read(book(NAV_ITEM, "", &pages, &[("OEBPS/nav.xhtml", &nav)]));
    assert_eq!(document.kind, Kind::Epub);
    assert_eq!(document.title, "The Keeper\u{2019}s Lamp");
    assert_eq!(document.author.as_deref(), Some("A. Keeper, B. Mate"));
    assert_eq!(document.language.as_deref(), Some("en-GB"));
    assert_eq!(titles(&document), ["-", "One: The Lamp", "Two"]);
    assert_eq!(
        script(&document),
        [
            "For the sea.",
            "# One",
            "The lamp was lit at dusk.",
            "# A section",
            "And it burned.",
            "Still the first chapter.",
            "The second."
        ]
    );
}

#[test]
fn a_book_of_the_older_kind_with_all_chapters_in_one_document_is_cut_at_their_places() {
    let ncx = r#"<?xml version="1.0"?><!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd"><ncx><navMap>
        <navPoint><navLabel><text>Contents</text></navLabel><content src="text/all.html#toc"/></navPoint>
        <navPoint><navLabel><text>CHAPTER I.[1] The Lamp</text></navLabel><content src="text/all.html#c1"/></navPoint>
        <navPoint><navLabel><text>CHAPTER II. The Sea</text></navLabel><content src="text/all.html#c2"/></navPoint></navMap></ncx>"#;
    let pages = [
        ("wrap.html", page("><p>Cover</p>")),
        (
            "all.html",
            page(
                r##"><h1>The Keeper's Lamp</h1><h2><a id="toc"/>Contents</h2><p><a href="#c1">I</a></p>
                <h2 id="c1">CHAPTER I.<a href="#f1">[1]</a> The Lamp</h2><p>One.</p><div><h2><a name="c2" id="c2"/>CHAPTER II. The Sea</h2></div><p>Two.</p>"##,
            ),
        ),
    ];
    let guide = r#"<reference type="cover" title="Cover" href="text/wrap.html"/><reference type="toc" href="text/all.html#toc"/>"#;
    let document = read(book("", guide, &pages, &[("OEBPS/toc.ncx", ncx)]));
    assert_eq!(titles(&document), ["The Keeper's Lamp", "CHAPTER I. The Lamp", "CHAPTER II. The Sea"]);
    assert_eq!(
        script(&document),
        ["# The Keeper's Lamp", "# CHAPTER I. The Lamp", "One.", "# CHAPTER II. The Sea", "Two."]
    );
}

#[test]
fn a_book_without_a_table_of_contents_has_a_chapter_to_a_document() {
    let pages = [("a.xhtml", page("><h1>First</h1><p>One.</p>")), ("b.xhtml", page("><p>Two.</p>"))];
    let document = read(book("", "", &pages, &[]));
    assert_eq!(titles(&document), ["First", "-"]);
}

#[test]
fn a_book_that_calls_all_of_itself_a_cover_is_read_whole() {
    let pages = [("a.xhtml", page("><p>The whole book.</p>"))];
    let document = read(book("", r#"<reference type="cover" href="text/a.xhtml"/>"#, &pages, &[]));
    assert_eq!(script(&document), ["The whole book."]);
}

fn encryption(algorithm: &str, entry: &str) -> String {
    format!(
        r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><EncryptedData xmlns="http://www.w3.org/2001/04/xmlenc#">
        <EncryptionMethod Algorithm="{algorithm}"/><KeyInfo xmlns="http://www.w3.org/2000/09/xmldsig#"><EncryptedKey><EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/></EncryptedKey></KeyInfo>
        <CipherData><CipherReference URI="{entry}"/></CipherData></EncryptedData></encryption>"#
    )
}

#[test]
fn a_copy_protected_book_is_told_from_one_with_scrambled_fonts() {
    let pages = [("a.xhtml", page("><p>One.</p>"))];
    let locked = encryption("http://www.w3.org/2001/04/xmlenc#aes128-cbc", "OEBPS/text/a.xhtml");
    let error = from_bytes(book("", "", &pages, &[("META-INF/encryption.xml", &locked)]), "a.epub");
    assert!(matches!(error, Err(IngestError::Protected(_))), "{error:?}");

    let fonts = encryption("http://www.idpf.org/2008/embedding", "OEBPS/fonts/a.otf");
    assert_eq!(script(&read(book("", "", &pages, &[("META-INF/encryption.xml", &fonts)]))), ["One."]);
}

#[test]
fn a_book_with_nothing_but_pictures_has_no_words() {
    let pages = [("a.xhtml", page(r#"><img src="1.png" alt="Page 1"/>"#))];
    assert_eq!(from_bytes(book("", "", &pages, &[]), "a.epub"), Err(IngestError::Empty));
}

#[test]
fn a_damaged_book_says_so() {
    let whole = book("", "", &[("a.xhtml", page("><p>One.</p>"))], &[]);
    let cut = from_bytes(whole[..whole.len() - 200].to_vec(), "a.epub");
    assert!(matches!(cut, Err(IngestError::Damaged(_))), "{cut:?}");
    let hollow = from_bytes(
        zipped(&[("mimetype", "application/epub+zip"), ("META-INF/container.xml", CONTAINER)]),
        "a.epub",
    );
    assert!(matches!(hollow, Err(IngestError::Damaged(_))), "{hollow:?}");
}

#[test]
fn a_book_that_names_one_document_a_thousand_times_reads_it_once() {
    let once = r#"<itemref idref="a.xhtml"/>"#;
    let package = format!(
        r#"<package><metadata/><manifest><item id="a.xhtml" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine>{}</spine></package>"#,
        once.repeat(1000)
    );
    let one = page("><p>One.</p>");
    let bytes = zipped(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &package),
        ("OEBPS/a.xhtml", &one),
    ]);
    assert_eq!(script(&read(bytes)), ["One."]);
}
