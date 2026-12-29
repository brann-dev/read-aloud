//! From elements to headings and paragraphs, as a person would read the page aloud.
//!
//! The rules, for web pages, e-books and HTML inside Markdown alike:
//!
//! - **Pictures** and what belongs to them (captions, drawings, formulas) are passed over.
//! - **An entry of a list** is a paragraph that ends as a sentence; in a numbered list it
//!   begins with its number: `2) Whisk the eggs.` (With `2.` the number would be cut off as
//!   a sentence of its own.)
//! - **A table** is read row by row: a row is one sentence, its cells separated by commas.
//!   A table that only arranges a page (lists, headings or paragraphs in its cells) is read
//!   as what is in it.
//! - **Program code** set apart from the text is left out; a name in the text is read.
//! - **Marks of footnotes** go, and so do the notes where the page says that they are notes.
//! - **Struck-out text** goes.

use std::collections::{HashMap, HashSet};

use dom_query::{NodeId, NodeRef};

use super::{Source, name, tokens};
use crate::clean;
use crate::outline::Piece;
use crate::text;

/// What was read of a document.
#[derive(Debug, Default)]
pub struct Blocks {
    pub pieces: Vec<Piece>,
    /// For each `id` that was asked for, the piece it is in or stands before.
    pub places: HashMap<String, usize>,
}

/// Reads everything inside `root`. `ids` are the places the caller wants to find again.
pub fn read(root: &NodeRef, source: Source, ids: &HashSet<String>) -> Blocks {
    let mut reader = Reader {
        source,
        ids,
        blocks: Blocks::default(),
        text: String::new(),
        heading: None,
        lists: Vec::new(),
        entries: 0,
        number: None,
        row: None,
        line_broken: false,
    };
    // Not a function that calls itself: a page can be nested deeper than a stack is.
    let Some(mut node) = root.first_child() else { return reader.blocks };
    loop {
        if reader.enter(&node) {
            if let Some(child) = node.first_child() {
                node = child;
                continue;
            }
            reader.leave(&node);
        }
        while node.next_sibling().is_none() {
            let Some(parent) = node.parent().filter(|parent| parent.id != root.id) else {
                reader.flush();
                return reader.blocks;
            };
            reader.leave(&parent);
            node = parent;
        }
        if let Some(next) = node.next_sibling() {
            node = next;
        }
    }
}

struct Reader<'a> {
    source: Source,
    ids: &'a HashSet<String>,
    blocks: Blocks,
    /// The paragraph being put together.
    text: String,
    heading: Option<u8>,
    /// The lists that are open: the next number of a numbered one.
    lists: Vec<Option<u32>>,
    /// How many entries of lists are open.
    entries: usize,
    /// The number of the entry that has just begun.
    number: Option<u32>,
    /// The row of a table that is being read as one sentence.
    row: Option<NodeId>,
    /// The last thing was a `<br>`: a second one ends the paragraph.
    line_broken: bool,
}

impl Reader<'_> {
    /// Takes in a node before its children. False when they are to be passed over.
    fn enter(&mut self, node: &NodeRef) -> bool {
        if node.is_text() {
            let text = node.text();
            self.line_broken &= text.trim().is_empty();
            self.text.push_str(&text);
            return false;
        }
        if !node.is_element() {
            return false;
        }
        let name = name(node);
        if self.row.is_none() && is_block(&name) {
            self.flush();
        } else if self.row.is_some() && is_block(&name) {
            self.text.push(' ');
        }
        if !self.ids.is_empty()
            && let Some(id) = node.id_attr()
            && self.ids.contains(&*id)
        {
            self.blocks.places.entry(id.to_string()).or_insert(self.blocks.pieces.len());
        }
        if is_left_out(node, &name, self.source) || is_note_mark(node, &name, &self.text) {
            return false;
        }
        match name.as_str() {
            "br" => self.line_break(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if self.row.is_none() => {
                self.heading = name[1..].parse().ok();
            }
            "ol" => self.lists.push(Some(first_number(node))),
            "ul" | "menu" | "dl" => self.lists.push(None),
            "li" => self.begin_entry(node),
            "dt" | "dd" => self.entries += 1,
            "tr" if self.row.is_none() && is_one_sentence(node) => self.row = Some(node.id),
            "td" | "th" if self.row.is_some() => self.begin_cell(),
            "q" => self.text.push('\u{201c}'),
            "pre" => {
                self.preformatted(node);
                return false;
            }
            "sup" => {
                if let Some(raised) = raised_number(&node.text()) {
                    self.text.push_str(&raised);
                    return false;
                }
            }
            _ => {}
        }
        true
    }

    /// Finishes with a node after its children.
    fn leave(&mut self, node: &NodeRef) {
        let name = name(node);
        match name.as_str() {
            "q" => self.text.push('\u{201d}'),
            "tr" if self.row == Some(node.id) => {
                self.row = None;
                self.entries += 1;
                self.flush();
                self.entries -= 1;
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if self.row.is_none() => {
                self.flush();
                self.heading = None;
            }
            "li" | "dt" | "dd" => {
                self.end_block();
                self.entries = self.entries.saturating_sub(1);
                self.number = None;
            }
            "ol" | "ul" | "menu" | "dl" => {
                self.end_block();
                self.lists.pop();
            }
            name if is_block(name) => self.end_block(),
            _ => {}
        }
    }

    fn end_block(&mut self) {
        if self.row.is_none() {
            self.flush();
        } else {
            self.text.push(' ');
        }
    }

    /// Ends the paragraph or heading that is being put together.
    fn flush(&mut self) {
        self.line_broken = false;
        let text = clean::tidy(&std::mem::take(&mut self.text));
        if !clean::has_words(&text) {
            return;
        }
        self.blocks.pieces.push(match self.heading {
            Some(level) => Piece::Heading { level, text },
            None if self.entries > 0 => {
                let text = clean::as_sentence(text);
                Piece::Paragraph(match self.number.take() {
                    Some(number) => format!("{number}) {text}"),
                    None => text,
                })
            }
            None => Piece::Paragraph(text),
        });
    }

    fn line_break(&mut self) {
        if self.line_broken && self.row.is_none() && self.heading.is_none() {
            self.flush();
        } else {
            self.text.push(' ');
            self.line_broken = true;
        }
    }

    fn begin_entry(&mut self, node: &NodeRef) {
        self.entries += 1;
        self.number = None;
        if let Some(Some(next)) = self.lists.last_mut() {
            let number = node.attr("value").and_then(|value| value.trim().parse().ok()).unwrap_or(*next);
            *next = number.saturating_add(1);
            self.number = Some(number);
        }
    }

    fn begin_cell(&mut self) {
        let kept = self.text.trim_end().len();
        self.text.truncate(kept);
        if !self.text.is_empty() {
            let closed = self.text.ends_with(['.', ',', ';', ':', '!', '?']);
            self.text.push_str(if closed { " " } else { ", " });
        }
    }

    /// Text with its line ends as written: program code, which is left out, or in a book
    /// also a letter, a verse, an inscription.
    fn preformatted(&mut self, node: &NodeRef) {
        if self.source == Source::Web || is_code(node) {
            return;
        }
        let text = node.text();
        if self.row.is_some() {
            self.text.push_str(&text);
        } else {
            self.blocks.pieces.extend(text::read(&text));
        }
    }
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "caption"
            | "center"
            | "dd"
            | "details"
            | "dialog"
            | "dir"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "html"
            | "legend"
            | "li"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "search"
            | "section"
            | "summary"
            | "table"
            | "tbody"
            | "td"
            | "tfoot"
            | "th"
            | "thead"
            | "tr"
            | "ul"
    )
}

/// Elements that hold no text of the page, or text that belongs to something not read.
fn is_left_out(node: &NodeRef, name: &str, source: Source) -> bool {
    let by_name = matches!(
        name,
        "applet"
            | "audio"
            | "button"
            | "canvas"
            | "datalist"
            | "del"
            | "dialog"
            | "embed"
            | "head"
            | "img"
            | "input"
            | "map"
            | "nav"
            | "object"
            | "picture"
            | "progress"
            | "rp"
            | "rt"
            | "rtc"
            | "s"
            | "select"
            | "strike"
            | "template"
            | "textarea"
            | "track"
            | "video"
    );
    by_name
        || (source == Source::Web && matches!(name, "aside" | "footer"))
        || (name == "figcaption" && node.parent().is_some_and(|figure| has_picture(&figure)))
        || is_hidden(node)
        || is_marked_as_left_out(node, source)
}

fn is_hidden(node: &NodeRef) -> bool {
    node.has_attr("hidden")
        || node.attr("aria-hidden").is_some_and(|value| value.eq_ignore_ascii_case("true"))
        || node.attr("style").is_some_and(|style| {
            let style: String = style.split_whitespace().collect::<String>().to_ascii_lowercase();
            style.contains("display:none") || style.contains("visibility:hidden")
        })
}

fn has_picture(figure: &NodeRef) -> bool {
    // A picture comes early in its figure; the bound is for a figure of a million captions.
    figure.descendants_it().take(200).any(|inside| {
        matches!(
            name(&inside).as_str(),
            "img" | "picture" | "video" | "audio" | "canvas" | "object" | "iframe"
        )
    })
}

/// What a book or a page says about its parts, in the words of EPUB (`epub:type`), of
/// accessibility (`role`) and of the class names in wide use.
fn is_marked_as_left_out(node: &NodeRef, source: Source) -> bool {
    let types = tokens(node, "epub:type");
    if types.iter().any(|kind| is_apparatus(kind)) {
        return true;
    }
    let role = node.attr("role").map(|role| role.to_ascii_lowercase()).unwrap_or_default();
    if role.strip_prefix("doc-").is_some_and(is_apparatus) || matches!(role.as_str(), "navigation" | "img") {
        return true;
    }
    let classes = tokens(node, "class");
    let has = |names: &[&str]| classes.iter().any(|class| names.contains(&class.as_str()));
    has(&[
        "footnote",
        "footnotes",
        "endnote",
        "endnotes",
        "pagenum",
        "pageno",
        "page-number",
        "pagebreak",
        "pg-boilerplate",
        "x-ebookmaker-pageno",
        "sr-only",
        "visually-hidden",
        "screen-reader-text",
    ]) || (source == Source::Web
        && has(&[
            // MediaWiki
            "mw-editsection",
            "reference",
            "references",
            "reflist",
            "refbegin",
            "navbox",
            "infobox",
            "hatnote",
            "metadata",
            "noprint",
            "sistersitebox",
            "toc",
            "thumbcaption",
            "gallerytext",
            "mw-cite-backlink",
            "shortdescription",
            "ambox",
            "catlinks",
            "printfooter",
            "mwe-math-element",
            // WordPress and others
            "wp-caption-text",
            "caption",
            "image-caption",
            "sharedaddy",
            "share-buttons",
            "social-share",
            "jp-relatedposts",
            "related-posts",
            "yarpp-related",
            "newsletter-signup",
            "post-tags",
            "headerlink",
            "anchorjs-link",
            "ad-slot",
            "advertisement",
            "post-navigation",
            "comment-respond",
        ]))
}

/// The parts of a book that are for finding one's way in it, not for reading: the names are
/// those of EPUB's structural vocabulary and, with `doc-` in front, of the web's.
pub fn is_apparatus(kind: &str) -> bool {
    matches!(
        kind,
        "backlink"
            | "colophon"
            | "copyright-page"
            | "cover"
            | "coverpage"
            | "endnote"
            | "endnotes"
            | "footnote"
            | "footnotes"
            | "halftitlepage"
            | "imprimatur"
            | "imprint"
            | "index"
            | "landmarks"
            | "loa"
            | "loi"
            | "lot"
            | "lov"
            | "note"
            | "noteref"
            | "notes"
            | "other-credits"
            | "page-list"
            | "pagebreak"
            | "pagelist"
            | "rearnote"
            | "rearnotes"
            | "seriespage"
            | "title-page"
            | "titlepage"
            | "toc"
            | "toc-brief"
    )
}

/// True for the small mark that leads to a footnote or back from one, and for the sign some
/// pages put beside a heading to link to it.
///
/// `before` is the paragraph so far: `Paris.<sup>3</sup>` is a mark, `10<sup>3</sup>` a number.
fn is_note_mark(node: &NodeRef, name: &str, before: &str) -> bool {
    let raised = name == "sup";
    let to_a_place = name == "a" && node.attr("href").is_some_and(|href| href.contains('#'));
    if !raised && !to_a_place {
        return false;
    }
    let text = clean::tidy(&node.text());
    if to_a_place && !clean::has_words(&text) {
        // "*", "\u{2020}", "\u{21a9}", "#", "\u{b6}", or a place with no text, which is no loss.
        return true;
    }
    let Some(form) = mark_form(&text) else { return false };
    if form == Mark::Bracketed {
        return true;
    }
    if raised {
        let leads_somewhere = node.descendants_it().any(|inside| inside.has_attr("href"));
        return leads_somewhere || (form != Mark::Letter && stands_after_a_word(before));
    }
    let raised_link = node.parent().is_some_and(|parent| self::name(&parent) == "sup")
        || node.descendants_it().any(|inside| self::name(&inside) == "sup");
    let called_one =
        tokens(node, "class").iter().any(|class| class.contains("note") || class.starts_with("fn"));
    raised_link || called_one
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// `[12]`, `(a)`, `{3}`
    Bracketed,
    /// `12`, `*`, `iv`
    Plain,
    /// `b`
    Letter,
}

/// The form of a footnote mark, or `None` when the text is not one.
fn mark_form(text: &str) -> Option<Mark> {
    let inside = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .or_else(|| text.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')))
        .or_else(|| text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')));
    let core = inside.unwrap_or(text).trim();
    let core = core.strip_prefix("note ").or(core.strip_prefix("Note ")).unwrap_or(core);
    let is_number = !core.is_empty() && core.len() <= 4 && core.bytes().all(|byte| byte.is_ascii_digit());
    let is_letter = core.len() == 1 && core.bytes().all(|byte| byte.is_ascii_alphabetic());
    let is_roman = (2..=6).contains(&core.len()) && core.bytes().all(|byte| b"ivxlc".contains(&byte));
    let is_sign = !core.is_empty() && core.chars().count() <= 3 && !clean::has_words(core);
    match inside {
        Some(_) if is_number || is_letter || is_roman || is_sign => Some(Mark::Bracketed),
        None if is_letter => Some(Mark::Letter),
        None if is_number || is_roman || is_sign => Some(Mark::Plain),
        _ => None,
    }
}

/// True when the text so far ends with a whole word or a mark that ends a sentence, after
/// which a small raised number is a note and not a power (`x\u{b2}`, `km\u{b2}`, `10\u{b3}`).
fn stands_after_a_word(before: &str) -> bool {
    let before = before.trim_end();
    if before.ends_with(['.', ',', ';', ':', '!', '?', '"', '\'', '\u{201d}', '\u{2019}', ')']) {
        return true;
    }
    let letters = before.chars().rev().take_while(|sign| sign.is_alphabetic()).count();
    let is_unit = ["sec", "min", "rad", "mol"].iter().any(|unit| before.ends_with(unit)) && letters == 3;
    letters > 2 && !is_unit
}

/// `<sup>3</sup>` as a character of its own, so that `10<sup>3</sup>` is not read as 103.
fn raised_number(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > 6 {
        return None;
    }
    text.chars()
        .map(|sign| match sign {
            '0' => Some('\u{2070}'),
            '1' => Some('\u{b9}'),
            '2' => Some('\u{b2}'),
            '3' => Some('\u{b3}'),
            '4'..='9' => char::from_u32(0x2070 + u32::from(sign) - u32::from('0')),
            '-' | '\u{2212}' => Some('\u{207b}'),
            '+' => Some('\u{207a}'),
            _ => None,
        })
        .collect()
}

fn first_number(list: &NodeRef) -> u32 {
    list.attr("start").and_then(|start| start.trim().parse().ok()).unwrap_or(1)
}

/// True for a row whose cells hold a few words each, and not a piece of the page's layout.
fn is_one_sentence(row: &NodeRef) -> bool {
    let cells: Vec<NodeRef> = row
        .element_children()
        .into_iter()
        .filter(|cell| matches!(name(cell).as_str(), "td" | "th"))
        .collect();
    cells.len() > 1
        && cells.iter().all(|cell| {
            let mut paragraphs = 0;
            cell.descendants_it().all(|inside| {
                let name = name(&inside);
                paragraphs += usize::from(name == "p");
                paragraphs <= 1
                    && !matches!(
                        name.as_str(),
                        "table"
                            | "ul"
                            | "ol"
                            | "dl"
                            | "pre"
                            | "blockquote"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                    )
            })
        })
}

fn is_code(node: &NodeRef) -> bool {
    let named = tokens(node, "class").iter().any(|class| {
        ["code", "program", "listing", "source", "screen", "console", "terminal", "highlight", "language-"]
            .iter()
            .any(|sign| class.contains(sign))
    });
    named || node.descendants_it().any(|inside| matches!(name(&inside).as_str(), "code" | "samp" | "kbd"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::parse;

    fn read_as(source: Source, html: &str) -> Vec<String> {
        let document = parse(html, source).expect("small enough");
        read(&document.root(), source, &HashSet::new()).pieces.into_iter().map(Piece::into_text).collect()
    }

    fn web(html: &str) -> Vec<String> {
        read_as(Source::Web, html)
    }

    fn book(html: &str) -> Vec<String> {
        read_as(Source::Book, html)
    }

    #[test]
    fn headings_and_paragraphs_come_in_the_order_of_the_page() {
        let document = parse(
            "<h2>A <em>title</em></h2><p>One\n two.</p>Loose text.<div>Three<p>four</p></div>",
            Source::Web,
        )
        .expect("small");
        let blocks = read(&document.root(), Source::Web, &HashSet::new());
        assert_eq!(
            blocks.pieces,
            [
                Piece::Heading { level: 2, text: "A title".into() },
                Piece::Paragraph("One two.".into()),
                Piece::Paragraph("Loose text.".into()),
                Piece::Paragraph("Three".into()),
                Piece::Paragraph("four".into()),
            ]
        );
    }

    #[test]
    fn entries_of_a_list_are_sentences_and_numbered_ones_say_their_number() {
        assert_eq!(web("<ul><li>Milk<li>Is there bread?</ul>"), ["Milk.", "Is there bread?"]);
        assert_eq!(
            web(
                "<ol start=3><li>Whisk<ul><li>slowly</ul><li><p>Bake</p><p>Wait</p></li><li value=9>Eat</ol>"
            ),
            ["3) Whisk.", "slowly.", "4) Bake.", "Wait.", "9) Eat."]
        );
        assert_eq!(web("<dl><dt>Lamp</dt><dd>It turns</dd></dl>"), ["Lamp.", "It turns."]);
    }

    #[test]
    fn a_table_is_read_row_by_row() {
        assert_eq!(
            web(
                "<table><caption>Towers</caption><tr><th>Name</th><th>Height</th></tr><tr><td><p>Skerry</p></td><td>30 m</td></tr></table>"
            ),
            ["Towers", "Name, Height.", "Skerry, 30 m."]
        );
        assert_eq!(web("<table><tr><td>One.</td><td></td><td>Two</td></tr></table>"), ["One. Two."]);
    }

    #[test]
    fn a_table_that_only_arranges_the_page_is_read_as_what_is_in_it() {
        assert_eq!(
            web("<table><tr><td><h2>Left</h2><p>One</p></td><td><p>Two</p><p>Three</p></td></tr></table>"),
            ["Left", "One", "Two", "Three"]
        );
        assert_eq!(web("<table><tr><td>Only one cell</td></tr></table>"), ["Only one cell"]);
    }

    #[test]
    fn code_is_left_out_and_a_name_in_the_text_is_read() {
        assert_eq!(
            web("<p>Call <code>open</code> first.</p><pre><code>open();</code></pre><p>Then wait.</p>"),
            ["Call open first.", "Then wait."]
        );
        assert_eq!(
            book("<pre class=\"programlisting\">open();</pre><pre>TO THE KEEPER\nCome at once</pre>"),
            ["TO THE KEEPER", "Come at once"]
        );
    }

    #[test]
    fn marks_of_footnotes_go_and_numbers_in_the_text_stay() {
        assert_eq!(
            web("<p>The sea<sup><a href=\"#n1\">1</a></sup> was grey.<a href=\"#n2\">[2]</a></p>"),
            ["The sea was grey."]
        );
        assert_eq!(
            web("<p>Nobody came.<sup>12</sup> Ever<a href=\"#x\"><sup>b</sup></a>.<a href=\"#y\">*</a></p>"),
            ["Nobody came. Ever."]
        );
        assert_eq!(
            web("<p>See chapter <a href=\"#c12\">12</a> and <a href=\"#a\">the notes</a>.</p>"),
            ["See chapter 12 and the notes."]
        );
        assert_eq!(
            web("<p>10<sup>6</sup> km<sup>2</sup> on the 1<sup>st</sup></p>"),
            ["10\u{2076} km\u{b2} on the 1st"]
        );
    }

    #[test]
    fn notes_that_say_so_go() {
        assert_eq!(
            book(
                "<p>Text.</p><aside epub:type=\"footnote\"><p>A note.</p></aside><div class=\"footnotes\"><p>Another.</p></div><aside>An aside.</aside>"
            ),
            ["Text.", "An aside."]
        );
        assert_eq!(
            book(
                "<p>On <span epub:type=\"pagebreak\">12</span>the <span class=\"pagenum\">[13]</span>way.</p>"
            ),
            ["On the way."]
        );
    }

    #[test]
    fn pictures_and_their_captions_go() {
        assert_eq!(
            web("<figure><img src=x alt=\"A tower\"><figcaption>The tower</figcaption></figure><p>Text.</p>"),
            ["Text."]
        );
        assert_eq!(
            web("<figure><blockquote>Said once.</blockquote><figcaption>The keeper</figcaption></figure>"),
            ["Said once.", "The keeper"]
        );
    }

    #[test]
    fn hidden_and_struck_out_text_goes() {
        assert_eq!(
            web(
                "<p>One<del> not</del><span hidden> no</span><span style=\"display: none\"> no</span><span aria-hidden=true>#</span>.</p>"
            ),
            ["One."]
        );
    }

    #[test]
    fn one_line_break_is_a_space_and_two_end_the_paragraph() {
        assert_eq!(web("<p>One,<br>two.<br><br>Three.</p>"), ["One, two.", "Three."]);
        assert_eq!(web("<h1>The <br><br> Tower</h1>"), ["The Tower"]);
    }

    #[test]
    fn a_place_is_the_piece_it_is_in_or_before() {
        let html = "<p>One</p><a id=\"b\"></a><h2 id=\"c\">Two</h2><p>Three <span id=\"d\">four</span></p><p id=\"e\"></p>";
        let document = parse(html, Source::Book).expect("small");
        let ids = ["b", "c", "d", "e"].map(String::from).into_iter().collect();
        let places = read(&document.root(), Source::Book, &ids).places;
        assert_eq!([places["b"], places["c"], places["d"], places["e"]], [1, 1, 2, 3]);
    }

    #[test]
    fn a_page_nested_deeper_than_a_stack_is_read() {
        let html =
            format!("{}deep{}", "<div><blockquote>".repeat(50_000), "</blockquote></div>".repeat(50_000));
        assert_eq!(web(&html), ["deep"]);
    }
}
