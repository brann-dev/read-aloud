//! Word documents (.docx).
//!
//! Read is the main text: paragraphs, and headings by their style. Left out are text boxes,
//! drawings, headers, footers, formulas, footnotes and their marks, hidden text, the table
//! of contents, and what a tracked change took out; what one put in is read. A list and a
//! table are read as in [`crate::html::blocks`], but the numbers that Word gives the entries
//! of a list are not in the text, and are not read.

use std::collections::HashMap;

use crate::archive::Archive;
use crate::outline::{self, Piece};
use crate::xml::{Start, Token, Xml};
use crate::{Document, IngestError, Kind, clean, language};

pub fn read(mut archive: Archive, file_title: String) -> Result<Document, IngestError> {
    let path = main_part(&mut archive)?;
    let source = archive
        .text(&path)?
        .ok_or_else(|| IngestError::Damaged(format!("the Word document has no {path}")))?;
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let styles = match archive.text(&format!("{folder}/styles.xml"))? {
        Some(source) => Styles::read(&source)?,
        None => Styles::default(),
    };
    let about = match archive.text("docProps/core.xml")? {
        Some(source) => about(&source)?,
        None => HashMap::new(),
    };
    let stated =
        |name: &str| about.get(name).map(|value| clean::tidy(value)).filter(|value| clean::has_words(value));
    let pieces = Body::new(&source, &path, &styles).read()?;
    // The title on the page is one somebody saw. The one in the file's properties is often
    // that of the document it was once copied from.
    let on_the_page = pieces.iter().find_map(|piece| match piece {
        Piece::Heading { level: 0, text } => Some(text.clone()),
        _ => None,
    });
    let title = on_the_page.or_else(|| stated("title")).or_else(|| outline::title(&pieces).map(String::from));
    Ok(Document {
        title: title.unwrap_or(file_title),
        author: stated("creator"),
        language: stated("language").or(styles.language).as_deref().and_then(language),
        site: None,
        kind: Kind::Word,
        chapters: outline::chapters(pieces),
    })
}

/// The entry with the main text, which `_rels/.rels` names: nearly always `word/document.xml`.
fn main_part(archive: &mut Archive) -> Result<String, IngestError> {
    if let Some(source) = archive.text("_rels/.rels")? {
        let mut xml = Xml::new(&source, "_rels/.rels");
        while let Some(token) = xml.next()? {
            if let Token::Start(tag) = token
                && tag.name == "Relationship"
                && tag.attribute("Type").is_some_and(|kind| kind.ends_with("/officeDocument"))
                && let Some(target) = tag.attribute("Target")
                && archive.has(target.trim_start_matches('/'))
            {
                return Ok(target.trim_start_matches('/').to_string());
            }
        }
    }
    Ok("word/document.xml".to_string())
}

/// The properties of the file: `title`, `creator`, `language`.
fn about(source: &str) -> Result<HashMap<String, String>, IngestError> {
    let mut found = HashMap::new();
    let mut text = String::new();
    let mut xml = Xml::new(source, "docProps/core.xml");
    while let Some(token) = xml.next()? {
        match token {
            Token::Start(_) => text.clear(),
            Token::Text(more) => text.push_str(&more),
            Token::End(name) => {
                found.entry(name).or_insert_with(|| std::mem::take(&mut text));
            }
        }
    }
    Ok(found)
}

/// What a paragraph's style says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Title,
    Heading(u8),
    /// A line of the table of contents.
    Contents,
}

#[derive(Debug, Default)]
struct Styles {
    roles: HashMap<String, Role>,
    /// The language the document is written in, unless a passage says otherwise.
    language: Option<String>,
}

impl Styles {
    fn read(source: &str) -> Result<Self, IngestError> {
        #[derive(Default)]
        struct Style {
            based_on: Option<String>,
            role: Option<Role>,
        }
        let mut styles: HashMap<String, Style> = HashMap::new();
        let mut language = None;
        let mut current: Option<(String, Style)> = None;
        let mut in_defaults = false;
        let mut xml = Xml::new(source, "word/styles.xml");
        while let Some(token) = xml.next()? {
            match token {
                Token::Start(tag) => match (tag.name.as_str(), &mut current) {
                    ("docDefaults", _) => in_defaults = true,
                    ("lang", _) if in_defaults => language = tag.attribute("val"),
                    ("style", _) => current = tag.attribute("styleId").map(|id| (id, Style::default())),
                    ("name", Some((_, style))) => {
                        style.role = tag.attribute("val").and_then(|name| role_of(&name)).or(style.role);
                    }
                    ("outlineLvl", Some((_, style))) => style.role = style.role.or(outline_role(&tag)),
                    ("basedOn", Some((_, style))) => style.based_on = tag.attribute("val"),
                    _ => {}
                },
                Token::End(name) if name == "style" => styles.extend(current.take()),
                Token::End(name) if name == "docDefaults" => in_defaults = false,
                _ => {}
            }
        }
        // A style somebody made ("My heading") is what the one it was made from is.
        let mut roles = HashMap::new();
        for id in styles.keys() {
            let mut next = styles.get(id);
            for _ in 0..20 {
                let Some(style) = next else { break };
                if let Some(role) = style.role {
                    roles.insert(id.clone(), role);
                    break;
                }
                next = style.based_on.as_ref().and_then(|id| styles.get(id));
            }
        }
        Ok(Self { roles, language })
    }
}

/// The styles Word brings have these names in every language of Word.
fn role_of(style: &str) -> Option<Role> {
    let style = style.to_lowercase();
    if style == "title" {
        return Some(Role::Title);
    }
    if style.starts_with("toc ") || style == "table of figures" {
        return Some(Role::Contents);
    }
    let level = style.strip_prefix("heading ")?.parse::<u8>().ok()?;
    (1..=9).contains(&level).then_some(Role::Heading(level))
}

/// The level in the document's outline, which counts from 0; 9 is body text.
fn outline_role(tag: &Start) -> Option<Role> {
    let level = tag.attribute("val")?.parse::<u8>().ok()?;
    (level < 9).then_some(Role::Heading(level + 1))
}

/// Elements that are passed over with all that is in them.
const LEFT_OUT: [&str; 11] = [
    "del",
    "moveFrom",
    "txbxContent",
    "drawing",
    "pict",
    "object",
    "Fallback",
    "oMath",
    "oMathPara",
    "sectPr",
    "instrText",
];

/// The main text while it is being read.
struct Body<'a> {
    xml: Xml<'a>,
    styles: &'a Styles,
    pieces: Vec<Piece>,
    text: String,
    paragraph: Paragraph,
    run: Run,
    in_text: bool,
    tables: Vec<Row>,
    /// Tables deeper inside tables than [`DEEPEST_TABLE`], which are read as paragraphs.
    deeper_tables: usize,
}

/// Each row hands what is in it on to the table around it. Nobody nests tables this deep.
const DEEPEST_TABLE: usize = 10;

#[derive(Default)]
struct Paragraph {
    role: Option<Role>,
    in_list: bool,
    /// The paragraph goes on with the next one: a tracked change took out its end, or it is
    /// the large first letter of the next.
    goes_on: bool,
    in_properties: bool,
}

#[derive(Default)]
struct Run {
    hidden: bool,
    raised: bool,
    /// The run is the mark of a footnote, also where its author chose the sign.
    is_note_mark: bool,
}

/// The row of a table that is being read: a list of cells, each a list of paragraphs.
#[derive(Default)]
struct Row {
    cells: Vec<Vec<Piece>>,
}

impl<'a> Body<'a> {
    fn new(source: &'a str, what: &'a str, styles: &'a Styles) -> Self {
        Self {
            xml: Xml::new(source, what),
            styles,
            pieces: Vec::new(),
            text: String::new(),
            paragraph: Paragraph::default(),
            run: Run::default(),
            in_text: false,
            tables: Vec::new(),
            deeper_tables: 0,
        }
    }

    fn read(mut self) -> Result<Vec<Piece>, IngestError> {
        // How deep inside elements that are passed over.
        let mut left_out = 0_usize;
        while let Some(token) = self.xml.next()? {
            match token {
                Token::Start(tag) if LEFT_OUT.contains(&tag.name.as_str()) => {
                    // In the properties of a paragraph the same word is a mark on its end.
                    self.paragraph.goes_on |=
                        tag.name == "del" && self.paragraph.in_properties && left_out == 0;
                    left_out += 1;
                }
                Token::End(name) if LEFT_OUT.contains(&name.as_str()) => {
                    left_out = left_out.saturating_sub(1)
                }
                _ if left_out > 0 => {}
                Token::Start(tag) => self.start(&tag),
                Token::Text(text) => {
                    if self.in_text && !self.run.hidden && !self.run.is_note_mark {
                        self.push(&text);
                    }
                }
                Token::End(name) => self.end(&name),
            }
        }
        self.end_paragraph();
        Ok(self.pieces)
    }

    fn start(&mut self, tag: &Start) {
        let is_on = || !matches!(tag.attribute("val").as_deref(), Some("0" | "false" | "off" | "none"));
        match tag.name.as_str() {
            "p" => {
                let goes_on = self.paragraph.goes_on;
                if !goes_on {
                    self.end_paragraph();
                }
                self.paragraph =
                    Paragraph { role: self.paragraph.role.filter(|_| goes_on), ..Paragraph::default() };
            }
            "pPr" => self.paragraph.in_properties = true,
            "pStyle" => {
                let role = tag.attribute("val").and_then(|id| self.styles.roles.get(&id)).copied();
                self.paragraph.role = role.or(self.paragraph.role);
            }
            "outlineLvl" if self.paragraph.role.is_none() => self.paragraph.role = outline_role(tag),
            "framePr" => self.paragraph.goes_on = tag.attribute("dropCap").is_some_and(|kind| kind != "none"),
            // Number 0 takes a paragraph out of the list its style puts it in.
            "numId" if self.paragraph.in_properties => self.paragraph.in_list = is_on(),
            "r" => self.run = Run::default(),
            "vanish" | "webHidden" if !self.paragraph.in_properties => self.run.hidden = is_on(),
            "vertAlign" => self.run.raised = tag.attribute("val").as_deref() == Some("superscript"),
            "footnoteReference" | "endnoteReference" | "commentReference" => self.run.is_note_mark = true,
            "t" => self.in_text = true,
            "tab" | "br" | "cr" | "ptab" if !self.paragraph.in_properties => self.text.push(' '),
            "noBreakHyphen" => self.text.push('-'),
            "tbl" => {
                self.end_paragraph();
                if self.tables.len() < DEEPEST_TABLE {
                    self.tables.push(Row::default());
                } else {
                    self.deeper_tables += 1;
                }
            }
            "tc" if self.deeper_tables == 0 => {
                if let Some(row) = self.tables.last_mut() {
                    row.cells.push(Vec::new());
                }
            }
            _ => {}
        }
    }

    fn end(&mut self, name: &str) {
        match name {
            "p" if !self.paragraph.goes_on => self.end_paragraph(),
            "pPr" => self.paragraph.in_properties = false,
            "t" => self.in_text = false,
            "tc" => self.end_paragraph(),
            "tbl" if self.deeper_tables > 0 => self.deeper_tables -= 1,
            "tr" if self.deeper_tables == 0 => self.end_row(),
            "tbl" => {
                self.tables.pop();
            }
            _ => {}
        }
    }

    /// Adds text of the current run. Raised digits become characters of their own, or
    /// `10` and a raised `6` would read as 106.
    fn push(&mut self, text: &str) {
        if self.run.raised && text.chars().all(|sign| sign.is_ascii_digit()) {
            self.text.extend(text.chars().map(clean::raised));
        } else {
            self.text.push_str(text);
        }
    }

    fn end_paragraph(&mut self) {
        let text = clean::tidy(&std::mem::take(&mut self.text));
        self.paragraph.goes_on = false;
        if !clean::has_words(&text) {
            return;
        }
        let piece = match self.paragraph.role {
            Some(Role::Contents) => return,
            Some(Role::Title) => Piece::Heading { level: 0, text },
            Some(Role::Heading(level)) => Piece::Heading { level, text },
            None if self.paragraph.in_list => Piece::Paragraph(clean::as_sentence(text)),
            None => Piece::Paragraph(text),
        };
        self.add(piece);
    }

    /// Puts a piece where it belongs: into the cell that is open, or into the text.
    fn add(&mut self, piece: Piece) {
        match self.tables.last_mut().and_then(|row| row.cells.last_mut()) {
            Some(cell) => cell.push(piece),
            None => self.pieces.push(piece),
        }
    }

    /// A row of short cells is one sentence; a row with several paragraphs or headings in a
    /// cell only arranges the page, and is read as what is in it.
    fn end_row(&mut self) {
        let Some(row) = self.tables.last_mut().map(std::mem::take) else { return };
        let cells: Vec<Vec<Piece>> = row.cells.into_iter().filter(|cell| !cell.is_empty()).collect();
        let is_one_sentence =
            cells.len() > 1 && cells.iter().all(|cell| matches!(cell.as_slice(), [Piece::Paragraph(_)]));
        let pieces: Vec<Piece> = if is_one_sentence {
            let mut sentence = String::new();
            for cell in cells.into_iter().flatten() {
                if !sentence.is_empty() {
                    sentence.push_str(if sentence.ends_with(['.', ',', ';', ':', '!', '?']) {
                        " "
                    } else {
                        ", "
                    });
                }
                sentence.push_str(cell.text());
            }
            vec![Piece::Paragraph(clean::as_sentence(sentence))]
        } else {
            cells.into_iter().flatten().collect()
        };
        // The row that is open now is that of a table around this one, if there is one.
        let own = self.tables.pop();
        for piece in pieces {
            self.add(piece);
        }
        self.tables.extend(own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styles() -> Styles {
        Styles::read(
            "<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val=\"en-GB\"/></w:rPr></w:rPrDefault></w:docDefaults>\
             <w:style w:styleId=\"Titel\"><w:name w:val=\"Title\"/></w:style>\
             <w:style w:styleId=\"berschrift1\"><w:name w:val=\"heading 1\"/></w:style>\
             <w:style w:styleId=\"Mine\"><w:name w:val=\"My heading\"/><w:basedOn w:val=\"berschrift1\"/></w:style>\
             <w:style w:styleId=\"Loop\"><w:name w:val=\"Loop\"/><w:basedOn w:val=\"Loop\"/></w:style>\
             <w:style w:styleId=\"Verzeichnis1\"><w:name w:val=\"toc 1\"/></w:style></w:styles>",
        )
        .expect("well formed")
    }

    fn pieces(body: &str) -> Vec<Piece> {
        let source = format!("<w:document><w:body>{body}</w:body></w:document>");
        Body::new(&source, "word/document.xml", &styles()).read().expect("well formed")
    }

    fn texts(body: &str) -> Vec<String> {
        pieces(body).into_iter().map(Piece::into_text).collect()
    }

    #[test]
    fn headings_are_told_by_their_style_also_in_another_language() {
        let body = "<w:p><w:pPr><w:pStyle w:val=\"Titel\"/></w:pPr><w:r><w:t>The Lamp</w:t></w:r></w:p>\
            <w:p><w:pPr><w:pStyle w:val=\"Mine\"/></w:pPr><w:r><w:t>One</w:t></w:r></w:p>\
            <w:p><w:pPr><w:pStyle w:val=\"Verzeichnis1\"/></w:pPr><w:r><w:t>One 3</w:t></w:r></w:p>\
            <w:p><w:pPr><w:outlineLvl w:val=\"1\"/></w:pPr><w:r><w:t>Two</w:t></w:r></w:p>\
            <w:p><w:pPr><w:pStyle w:val=\"Loop\"/></w:pPr><w:r><w:t>Te</w:t></w:r><w:r><w:t xml:space=\"preserve\">xt. </w:t></w:r></w:p>";
        assert_eq!(
            pieces(body),
            [
                Piece::Heading { level: 0, text: "The Lamp".into() },
                Piece::Heading { level: 1, text: "One".into() },
                Piece::Heading { level: 2, text: "Two".into() },
                Piece::Paragraph("Text.".into()),
            ]
        );
        assert_eq!(styles().language.as_deref(), Some("en-GB"));
    }

    #[test]
    fn tracked_deletions_go_and_insertions_stay() {
        let body = "<w:p><w:r><w:t>The sea was </w:t></w:r><w:del><w:r><w:delText>blue</w:delText><w:t>blue</w:t></w:r></w:del>\
            <w:ins><w:r><w:t>grey</w:t></w:r></w:ins><w:moveFrom><w:r><w:t> moved</w:t></w:r></w:moveFrom><w:r><w:t>.</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["The sea was grey."]);
    }

    #[test]
    fn a_paragraph_whose_end_was_deleted_goes_on_with_the_next() {
        let body = "<w:p><w:pPr><w:rPr><w:del w:id=\"1\"/></w:rPr></w:pPr><w:r><w:t xml:space=\"preserve\">One </w:t></w:r></w:p>\
            <w:p><w:r><w:t>line.</w:t></w:r></w:p><w:p><w:r><w:t>Two.</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["One line.", "Two."]);
    }

    #[test]
    fn a_large_first_letter_belongs_to_its_word() {
        let body = "<w:p><w:pPr><w:framePr w:dropCap=\"drop\" w:lines=\"3\"/></w:pPr><w:r><w:t>D</w:t></w:r></w:p><w:p><w:r><w:t>rop caps.</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["Drop caps."]);
    }

    #[test]
    fn marks_of_footnotes_text_boxes_and_hidden_text_go() {
        let body = "<w:p><w:r><w:t>One</w:t></w:r><w:r><w:footnoteReference w:id=\"2\" w:customMarkFollows=\"1\"/><w:t>*</w:t></w:r>\
            <w:r><w:t>.</w:t></w:r><w:r><mc:AlternateContent><mc:Choice><w:drawing><wps:txbx><w:txbxContent><w:p><w:r><w:t>In a box</w:t></w:r></w:p></w:txbxContent></wps:txbx></w:drawing></mc:Choice>\
            <mc:Fallback><w:pict><w:txbxContent><w:p><w:r><w:t>In a box</w:t></w:r></w:p></w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r>\
            <w:r><w:rPr><w:vanish/></w:rPr><w:t>hidden</w:t></w:r><w:r><w:rPr><w:vanish w:val=\"0\"/></w:rPr><w:t xml:space=\"preserve\"> Two.</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["One. Two."]);
    }

    #[test]
    fn a_field_is_read_by_its_result() {
        let body = "<w:p><w:r><w:t xml:space=\"preserve\">See page </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>PAGEREF x</w:instrText></w:r>\
            <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>12</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:t>.</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["See page 12."]);
    }

    #[test]
    fn an_entry_of_a_list_is_a_sentence() {
        let body = "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"3\"/></w:numPr></w:pPr><w:r><w:t>Milk</w:t></w:r></w:p>\
            <w:p><w:pPr><w:numPr><w:numId w:val=\"0\"/></w:numPr></w:pPr><w:r><w:t>Not a list</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["Milk.", "Not a list"]);
    }

    #[test]
    fn a_table_is_read_row_by_row_and_one_for_layout_as_what_is_in_it() {
        let cell = |text: &str| format!("<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>");
        let table = format!(
            "<w:tbl><w:tr>{}{}</w:tr><w:tr>{}<w:tc><w:p/></w:tc></w:tr></w:tbl>",
            cell("Skerry"),
            cell("30 m"),
            cell("Alone")
        );
        assert_eq!(texts(&table), ["Skerry, 30 m.", "Alone"]);
        let around = format!(
            "<w:tbl><w:tr>{}<w:tc>{table}<w:p><w:r><w:t>Last</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>After</w:t></w:r></w:p>",
            cell("First")
        );
        assert_eq!(texts(&around), ["First", "Skerry, 30 m.", "Alone", "Last", "After"]);
    }

    #[test]
    fn tables_inside_tables_without_end_are_read() {
        let (open, close) =
            ("<w:tbl><w:tr><w:tc><w:p><w:r><w:t>One</w:t></w:r></w:p>", "</w:tc></w:tr></w:tbl>");
        assert_eq!(texts(&format!("{}{}", open.repeat(20_000), close.repeat(20_000))).len(), 20_000);
    }

    #[test]
    fn a_raised_number_is_not_read_into_the_one_before_it() {
        let body = "<w:p><w:r><w:t>10</w:t></w:r><w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:t>6</w:t></w:r></w:p>";
        assert_eq!(texts(body), ["10\u{2076}"]);
    }
}
