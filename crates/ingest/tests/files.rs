//! Files of the other kinds, through the front door.

mod common;

use common::{script, titles, zipped};
use readaloud_ingest::{IngestError, Kind, from_bytes, from_path};

fn word(body: &str) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    zipped(&[
        (
            "[Content_Types].xml",
            r#"<Types><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "docProps/core.xml",
            r#"<cp:coreProperties><dc:title>Old template</dc:title><dc:creator>A. Keeper</dc:creator><cp:lastModifiedBy>B</cp:lastModifiedBy></cp:coreProperties>"#,
        ),
        (
            "word/styles.xml",
            r#"<w:styles><w:style w:styleId="T"><w:name w:val="Title"/></w:style><w:style w:styleId="H1"><w:name w:val="heading 1"/></w:style></w:styles>"#,
        ),
        ("word/document.xml", &document),
        ("word/header1.xml", "<w:hdr><w:p><w:r><w:t>A header</w:t></w:r></w:p></w:hdr>"),
        ("word/footnotes.xml", "<w:footnotes><w:p><w:r><w:t>A note</w:t></w:r></w:p></w:footnotes>"),
    ])
}

fn paragraph(style: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

#[test]
fn a_word_document_is_read_with_its_title_and_chapters() {
    let body = [
        paragraph("T", "The Lamp"),
        paragraph("H1", "One"),
        paragraph("", "A &amp; b."),
        paragraph("H1", "Two"),
        paragraph("", "C."),
    ];
    let document = from_bytes(word(&body.concat()), "report.docx").expect("a readable document");
    assert_eq!(document.kind, Kind::Word);
    assert_eq!(document.title, "The Lamp", "the title on the page, not the one in the properties");
    assert_eq!(document.author.as_deref(), Some("A. Keeper"));
    assert_eq!(titles(&document), ["The Lamp", "One", "Two"]);
    assert_eq!(script(&document), ["# The Lamp", "# One", "A & b.", "# Two", "C."]);
}

#[test]
fn a_word_document_without_words_is_empty() {
    assert_eq!(from_bytes(word("<w:p/>"), "report.docx"), Err(IngestError::Empty));
}

#[test]
fn a_text_file_is_called_by_its_name() {
    let folder = std::env::temp_dir().join(format!("readaloud-ingest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the test");
    let path = folder.join("The_Lamp.txt");
    std::fs::write(&path, b"\xef\xbb\xbfOne \xe2\x80\x93 \xef\xac\x81rst.\r\n\r\nTwo.").expect("the file");
    let document = from_path(&path).expect("a text");
    let missing = from_path(&folder.join("missing.txt"));
    std::fs::remove_dir_all(&folder).expect("the test's own folder");
    assert_eq!((document.title.as_str(), document.kind), ("The Lamp", Kind::Text));
    assert_eq!(script(&document), ["One \u{2013} first.", "Two."]);
    assert_eq!(document.chapters[0].text(), "One \u{2013} first.\n\nTwo.");
    assert!(matches!(missing, Err(IngestError::Damaged(_))), "{missing:?}");
}

#[test]
fn markdown_is_told_by_the_name() {
    let document = from_bytes(b"# The Lamp\n\n*One.*".to_vec(), "lamp.md").expect("Markdown");
    assert_eq!((document.title.as_str(), document.kind), ("The Lamp", Kind::Markdown));
    assert_eq!(script(&document), ["# The Lamp", "One."]);
}

#[test]
fn a_saved_page_without_an_article_is_read_whole() {
    let page = b"<!DOCTYPE html><html lang=\"en\"><title>Opening times</title><body><h1>Harbour office</h1><p>Monday: nine to five.</p></body></html>";
    let document = from_bytes(page.to_vec(), "times.html").expect("a page");
    assert_eq!((document.title.as_str(), document.kind), ("Opening times", Kind::Web));
    assert_eq!(script(&document), ["# Harbour office", "Monday: nine to five."]);
}

#[test]
fn a_file_without_words_is_empty() {
    for (bytes, name) in [
        (&b""[..], "a.txt"),
        (b" \n\t\n", "a.txt"),
        (b"* * *\n---\n", "a.md"),
        (b"<html><body></body></html>", "a.html"),
    ] {
        assert_eq!(from_bytes(bytes.to_vec(), name), Err(IngestError::Empty), "{name}");
    }
}

#[test]
fn other_archives_and_programs_are_not_read() {
    let sheet = zipped(&[(
        "[Content_Types].xml",
        r#"<Types><Override ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#,
    )]);
    for bytes in [sheet, zipped(&[("one.txt", "One.")]), b"\x7fELF\x02\x01\x01\0\0\0\0\0".to_vec()] {
        let error = from_bytes(bytes, "a.docx");
        assert!(matches!(error, Err(IngestError::Unsupported(_))), "{error:?}");
    }
}
