//! Markdown, read as a person would read it aloud.
//!
//! The rules are those of [`crate::html::blocks`]: an entry of a list is a sentence, with its
//! number in a numbered list; a table is read row by row, the cells of a row separated by
//! commas; code blocks, pictures, formulas set apart, struck-out text, footnotes and their
//! marks are left out. A link is its text, without the address.

use std::collections::HashSet;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::html::{self, Source};
use crate::outline::{self, Piece};
use crate::{Document, IngestError, Kind, clean, language};

pub fn read(source: &str, file_title: String) -> Result<Document, IngestError> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    let mut reader = Reader::default();
    for event in Parser::new_ext(source, options) {
        reader.take(event)?;
    }
    reader.flush();
    let stated = |name: &str| value_of(&reader.front, name).map(|value| clean::tidy(&value));
    let title = stated("title")
        .filter(|title| clean::has_words(title))
        .or_else(|| outline::title(&reader.pieces).map(String::from))
        .unwrap_or(file_title);
    Ok(Document {
        title,
        author: stated("author").filter(|author| clean::has_words(author)),
        language: stated("lang").or_else(|| stated("language")).as_deref().and_then(language),
        site: None,
        kind: Kind::Markdown,
        chapters: outline::chapters(reader.pieces),
    })
}

#[derive(Default)]
struct Reader {
    pieces: Vec<Piece>,
    text: String,
    heading: Option<u8>,
    /// The lists that are open: the next number of a numbered one.
    lists: Vec<Option<u64>>,
    entries: usize,
    /// The number of the entry that has just begun.
    number: Option<u64>,
    in_table: bool,
    /// How many parts that are left out are open around here.
    left_out: usize,
    /// The HTML of a block that is being put together.
    html: Option<String>,
    /// The lines between `---` at the top of the file.
    front: String,
    in_front: bool,
}

impl Reader {
    fn take(&mut self, event: Event) -> Result<(), IngestError> {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag)?,
            Event::Text(text) if self.in_front => self.front.push_str(&text),
            Event::Html(source) => {
                if let Some(html) = &mut self.html {
                    html.push_str(&source);
                }
            }
            _ if self.left_out > 0 => {}
            Event::Text(text) | Event::Code(text) | Event::InlineMath(text) => self.text.push_str(&text),
            Event::SoftBreak | Event::HardBreak => self.text.push(' '),
            Event::InlineHtml(tag) if tag.to_ascii_lowercase().starts_with("<br") => self.text.push(' '),
            Event::InlineHtml(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_)
            | Event::TaskListMarker(_)
            | Event::Rule => {}
        }
        Ok(())
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = Some(level as u8);
            }
            Tag::List(first) => {
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();
                self.entries += 1;
                self.number = None;
                if let Some(Some(next)) = self.lists.last_mut() {
                    self.number = Some(*next);
                    *next += 1;
                }
            }
            Tag::HtmlBlock => {
                self.flush();
                self.html = Some(String::new());
            }
            Tag::MetadataBlock(_) => self.in_front = true,
            Tag::CodeBlock(_) | Tag::FootnoteDefinition(_) => {
                self.flush();
                self.left_out += 1;
            }
            Tag::Image { .. } | Tag::Strikethrough => self.left_out += 1,
            Tag::Table(_) => {
                self.flush();
                self.in_table = true;
            }
            Tag::TableCell => {
                let kept = self.text.trim_end().len();
                self.text.truncate(kept);
                if !self.text.is_empty() {
                    let closed = self.text.ends_with(['.', ',', ';', ':', '!', '?']);
                    self.text.push_str(if closed { " " } else { ", " });
                }
            }
            Tag::Paragraph | Tag::BlockQuote(_) => self.flush(),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) -> Result<(), IngestError> {
        match tag {
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = None;
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::Item => {
                self.flush();
                self.entries = self.entries.saturating_sub(1);
                self.number = None;
            }
            TagEnd::HtmlBlock => {
                let source = self.html.take().unwrap_or_default();
                if self.left_out == 0 {
                    let page = html::parse(&source, Source::Book)?;
                    self.pieces
                        .extend(html::blocks::read(&page.root(), Source::Book, &HashSet::new()).pieces);
                }
            }
            TagEnd::MetadataBlock(_) => self.in_front = false,
            TagEnd::CodeBlock | TagEnd::FootnoteDefinition => {
                self.flush();
                self.left_out = self.left_out.saturating_sub(1);
            }
            TagEnd::Image | TagEnd::Strikethrough => self.left_out = self.left_out.saturating_sub(1),
            TagEnd::TableHead | TagEnd::TableRow => self.flush(),
            TagEnd::Table => self.in_table = false,
            TagEnd::Paragraph | TagEnd::BlockQuote(_) => self.flush(),
            _ => {}
        }
        Ok(())
    }

    /// Ends the paragraph, heading or row that is being put together.
    fn flush(&mut self) {
        let text = clean::tidy(&std::mem::take(&mut self.text));
        if !clean::has_words(&text) {
            return;
        }
        self.pieces.push(match self.heading {
            Some(level) => Piece::Heading { level, text },
            None if self.in_table => Piece::Paragraph(clean::as_sentence(text)),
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
}

/// The value of `name: value` or `name = "value"` at the start of a line. Values that are
/// more than a word or a sentence are left alone: this is not a reader of YAML.
fn value_of(front: &str, name: &str) -> Option<String> {
    front.lines().find_map(|line| {
        let value = line.strip_prefix(name)?.trim_start().strip_prefix([':', '='])?.trim();
        let quoted = value
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .or_else(|| value.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')));
        (!value.is_empty() && !value.starts_with(['[', '{', '|', '>', '&']))
            .then(|| quoted.unwrap_or(value).to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Block;

    fn document(source: &str) -> Document {
        read(source, "The file".to_string()).expect("small")
    }

    fn texts(source: &str) -> Vec<String> {
        document(source)
            .chapters
            .iter()
            .flat_map(|chapter| chapter.blocks.iter().map(|block| block.text().to_string()))
            .collect()
    }

    #[test]
    fn no_markup_is_read() {
        assert_eq!(
            texts(
                "A *very* **old** `lamp` and a [link](https://example.org \"T\"), a hard  \nbreak\nand an \\*escape\\* &amp; more.\n\n> Quoted.\n\n---\n"
            ),
            ["A very old lamp and a link, a hard break and an *escape* & more.", "Quoted."]
        );
    }

    #[test]
    fn headings_are_headings_and_make_chapters() {
        let document = document("# The Lamp\n\nBefore.\n\n## One\n\nA.\n\nTwo\n---\n\nB.\n");
        assert_eq!(document.title, "The Lamp");
        let titles: Vec<_> = document.chapters.iter().map(|chapter| chapter.title.as_deref()).collect();
        assert_eq!(titles, [Some("The Lamp"), Some("One"), Some("Two")]);
        assert_eq!(
            document.chapters[1].blocks,
            [Block::Heading("One".into()), Block::Paragraph("A.".into())]
        );
    }

    #[test]
    fn a_file_without_a_title_is_called_by_its_name() {
        assert_eq!(document("Only text.").title, "The file");
    }

    #[test]
    fn lists_are_sentences_and_numbered_ones_say_their_number() {
        assert_eq!(
            texts("- Milk\n- Is there bread?\n  - rye\n\n3. Whisk\n4. Bake\n\n   Wait.\n\n- [x] Done\n"),
            ["Milk.", "Is there bread?", "rye.", "3) Whisk.", "4) Bake.", "Wait.", "Done."]
        );
    }

    #[test]
    fn code_blocks_are_left_out() {
        assert_eq!(texts("One.\n\n```rust\nlet a = 1;\n```\n\n    indented();\n\nTwo.\n"), ["One.", "Two."]);
    }

    #[test]
    fn a_table_is_read_row_by_row() {
        assert_eq!(
            texts("| Name | Height |\n|---|---:|\n| Skerry | 30 m |\n| Bell. | |\n"),
            ["Name, Height.", "Skerry, 30 m.", "Bell."]
        );
    }

    #[test]
    fn pictures_footnotes_and_struck_out_text_are_left_out() {
        assert_eq!(
            texts("![A tower](a.png)\n\nThe sea[^1] was ~~blue~~ grey.\n\n[^1]: A note.\n"),
            ["The sea was grey."]
        );
    }

    #[test]
    fn html_in_markdown_is_read_as_html() {
        assert_eq!(
            texts(
                "<div align=\"center\"><img src=\"a.png\"><b>The Lamp</b></div>\n\nOne<br>two <kbd>x</kbd>.\n\n<!-- a comment -->\n"
            ),
            ["The Lamp", "One two x."]
        );
    }

    #[test]
    fn what_stands_between_dashes_at_the_top_is_about_the_file() {
        let document = document(
            "---\ntitle: \"The Lamp: a story\"\nauthor: A. Keeper\nlang: en-GB\ntags: [a, b]\n---\n\nText.\n",
        );
        assert_eq!(document.title, "The Lamp: a story");
        assert_eq!(document.author.as_deref(), Some("A. Keeper"));
        assert_eq!(document.language.as_deref(), Some("en-GB"));
        assert_eq!(document.chapters.len(), 1);
        assert_eq!(document.chapters[0].text(), "Text.");
    }
}
