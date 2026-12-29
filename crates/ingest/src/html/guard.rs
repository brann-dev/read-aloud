//! What stands between a page from anywhere and the HTML parser.
//!
//! The parser follows the HTML standard, and the standard never gives up: unclosed tags
//! pile up inside each other, and each open `<b>` is opened again in every paragraph that
//! follows. A page of a few megabytes can be written so that it takes hours, or all the
//! memory there is. So the source is gone over once, in one pass, and handed on without:
//!
//! - scripts, styles, comments and drawings, which are never read (the page's own
//!   description of itself, JSON-LD, stays);
//! - tags nested deeper than any page nests them (their text stays);
//! - the attributes of tags that have hundreds of them.
//!
//! It also writes out XHTML's short form. `<a id="p1"/>` is a whole element in an e-book and
//! only a start tag to an HTML parser, which would then put the rest of the book in a link.

use std::collections::{HashMap, HashSet};

use crate::IngestError;
use crate::limits::{HTML_DEPTH, HTML_FORMATTING_DEPTH, HTML_TAG_ATTRIBUTES, HTML_TAGS};

/// Elements that have no end tag.
const VOID: [&str; 16] = [
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input", "link",
    "meta", "param", "source", "wbr",
];
/// Elements the parser closes by itself when the next one comes, so that a page may leave
/// out their end tags by the thousand.
const CLOSED_BY_THE_NEXT: [&str; 21] = [
    "html", "head", "body", "p", "li", "dd", "dt", "tr", "td", "th", "tbody", "thead", "tfoot", "option",
    "optgroup", "colgroup", "rt", "rp", "rb", "rtc", "a",
];
/// Elements that the standard calls formatting and opens again in later paragraphs.
const FORMATTING: [&str; 13] =
    ["b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u"];
/// Elements whose content is taken out together with them.
const TAKEN_OUT: [&str; 7] = ["script", "style", "svg", "math", "iframe", "noembed", "noframes"];
/// Elements whose content is text up to their end tag, whatever is in it.
const RAW_TEXT: [&str; 3] = ["title", "textarea", "xmp"];

/// The source, fit for the parser. `xhtml` for a document inside an e-book.
pub fn make_safe(source: &str, xhtml: bool) -> Result<String, IngestError> {
    let mut guard = Guard {
        source,
        out: String::with_capacity(source.len()),
        xhtml,
        tags: 0,
        open: Vec::new(),
        formatting: 0,
        left_out: HashMap::new(),
        no_more: HashSet::new(),
    };
    guard.run()?;
    Ok(guard.out)
}

struct Guard<'a> {
    source: &'a str,
    out: String,
    xhtml: bool,
    tags: usize,
    /// The elements that are open and count towards the depth.
    open: Vec<&'a str>,
    formatting: usize,
    /// Start tags that were left out, by name, whose end tags are to go as well.
    left_out: HashMap<String, usize>,
    /// Ends that were searched for and are not in the rest of the source, so that a
    /// thousand unclosed comments are not a thousand searches.
    no_more: HashSet<&'static str>,
}

impl<'a> Guard<'a> {
    fn run(&mut self) -> Result<(), IngestError> {
        let source = self.source;
        let mut at = 0;
        while let Some(found) = source[at..].find('<') {
            let start = at + found;
            self.out.push_str(&source[at..start]);
            let rest = &source[start..];
            at = if rest.starts_with("<!--") {
                self.after(start + 4, "-->").unwrap_or(source.len())
            } else if rest.starts_with("<![CDATA[") {
                let text = start + 9;
                let end = self.after(text, "]]>");
                self.out
                    .push_str(&source[text..end.map_or(source.len(), |end| end - 3)].replace('<', "&lt;"));
                end.unwrap_or(source.len())
            } else if rest.starts_with("<?") || rest.starts_with("<!") {
                let end = rest.find('>').map_or(source.len(), |end| start + end + 1);
                if rest.len() > 9 && rest.as_bytes()[..9].eq_ignore_ascii_case(b"<!doctype") {
                    self.out.push_str(&source[start..end]);
                }
                end
            } else if rest[1..].starts_with(|sign: char| sign.is_ascii_alphabetic()) {
                self.start_tag(start)?
            } else if rest.starts_with("</") {
                self.end_tag(start)
            } else {
                self.out.push_str("&lt;");
                start + 1
            };
        }
        self.out.push_str(&source[at..]);
        Ok(())
    }

    /// The place after the next `end` from `from` on.
    fn after(&mut self, from: usize, end: &'static str) -> Option<usize> {
        if self.no_more.contains(end) {
            return None;
        }
        let found = self.source[from..].find(end).map(|at| from + at + end.len());
        if found.is_none() {
            self.no_more.insert(end);
        }
        found
    }

    /// Where the end tag of `name` begins, from `from` on, in capitals or not.
    fn end_tag_of(&mut self, from: usize, name: &'static str) -> Option<usize> {
        if self.no_more.contains(name) {
            return None;
        }
        let bytes = self.source.as_bytes();
        let found = self.source[from..].match_indices("</").map(|(at, _)| from + at).find(|at| {
            bytes
                .get(at + 2..at + 2 + name.len())
                .is_some_and(|found| found.eq_ignore_ascii_case(name.as_bytes()))
        });
        if found.is_none() {
            self.no_more.insert(name);
        }
        found
    }

    /// Handles the start tag at `start` and returns where to go on.
    fn start_tag(&mut self, start: usize) -> Result<usize, IngestError> {
        let tag = Tag::at(self.source, start);
        self.tags += 1;
        if self.tags > HTML_TAGS {
            return Err(IngestError::TooLarge(format!("an HTML document with more than {HTML_TAGS} tags")));
        }
        let lower = tag.name.to_ascii_lowercase();
        let name = lower.as_str();
        let alone = tag.closes_itself && self.xhtml;

        if let Some(name) = TAKEN_OUT.into_iter().find(|taken| *taken == name) {
            if alone || (tag.closes_itself && matches!(name, "svg" | "math")) {
                return Ok(tag.end);
            }
            let Some(end) = self.end_tag_of(tag.end, name) else { return Ok(tag.end) };
            if name == "script" && self.source[start..tag.end].contains("ld+json") {
                self.out.push_str(&self.source[start..end]);
                self.out.push_str("</script>");
            }
            return Ok(self.source[end..].find('>').map_or(self.source.len(), |close| end + close + 1));
        }
        if let Some(name) = RAW_TEXT.into_iter().find(|raw| *raw == name) {
            if !alone && let Some(end) = self.end_tag_of(tag.end, name) {
                self.out.push('<');
                self.out.push_str(name);
                self.out.push('>');
                self.out.push_str(&self.source[tag.end..end].replace('<', "&lt;"));
                self.out.push_str("</");
                self.out.push_str(name);
                self.out.push('>');
                return Ok(self.source[end..].find('>').map_or(self.source.len(), |close| end + close + 1));
            }
            return Ok(tag.end);
        }

        let void = VOID.contains(&name);
        let counted = !void && !alone && !CLOSED_BY_THE_NEXT.contains(&name);
        if counted {
            let formatting = FORMATTING.contains(&name);
            if self.open.len() >= HTML_DEPTH || (formatting && self.formatting >= HTML_FORMATTING_DEPTH) {
                *self.left_out.entry(lower).or_default() += 1;
                return Ok(tag.end);
            }
            self.open.push(tag.name);
            self.formatting += usize::from(formatting);
        }
        self.out.push('<');
        self.out.push_str(tag.name);
        if !tag.overloaded {
            self.out.push_str(tag.attributes);
        }
        self.out.push('>');
        if alone && !void {
            self.out.push_str("</");
            self.out.push_str(tag.name);
            self.out.push('>');
        }
        Ok(tag.end)
    }

    fn end_tag(&mut self, start: usize) -> usize {
        let rest = &self.source[start..];
        let end = rest.find('>').map_or(self.source.len(), |end| start + end + 1);
        let name: &str = name_at(self.source, start + 2);
        if let Some(count) = self.left_out.get_mut(&name.to_ascii_lowercase())
            && *count > 0
        {
            *count -= 1;
            return end;
        }
        if let Some(place) = self.open.iter().rposition(|open| open.eq_ignore_ascii_case(name)) {
            for closed in self.open.drain(place..) {
                self.formatting -= usize::from(FORMATTING.iter().any(|one| one.eq_ignore_ascii_case(closed)));
            }
        }
        self.out.push_str(&self.source[start..end]);
        end
    }
}

/// One start tag of the source.
struct Tag<'a> {
    name: &'a str,
    /// Everything between the name and the closing bracket, without a slash at its end.
    attributes: &'a str,
    /// Where the tag ends, after its bracket.
    end: usize,
    closes_itself: bool,
    /// More attributes than any page needs: the parser compares each with all the others.
    overloaded: bool,
}

impl<'a> Tag<'a> {
    /// Reads the tag whose `<` is at `start`. A `>` inside a quoted value does not end it.
    fn at(source: &'a str, start: usize) -> Self {
        let name = name_at(source, start + 1);
        let from = start + 1 + name.len();
        let mut quote = None;
        let mut value_begins = false;
        let mut words = 0;
        let mut before = b' ';
        let mut end = source.len();
        for (at, byte) in source.as_bytes().iter().copied().enumerate().skip(from) {
            if let Some(open) = quote {
                if byte == open {
                    quote = None;
                }
            } else if byte == b'>' {
                end = at;
                break;
            } else if value_begins && matches!(byte, b'"' | b'\'') {
                quote = Some(byte);
                value_begins = false;
            } else if byte == b'=' {
                value_begins = true;
            } else if !byte.is_ascii_whitespace() {
                value_begins = false;
                // An attribute can also begin right after a slash or a quoted value.
                words += usize::from(before.is_ascii_whitespace() || matches!(before, b'/' | b'"' | b'\''));
            }
            before = byte;
        }
        let inside = &source[from..end];
        let attributes = inside.trim_end().strip_suffix('/');
        Self {
            name,
            attributes: attributes.unwrap_or(inside),
            end: (end + 1).min(source.len()),
            closes_itself: attributes.is_some(),
            overloaded: words > HTML_TAG_ATTRIBUTES,
        }
    }
}

fn name_at(source: &str, from: usize) -> &str {
    let rest = source.get(from..).unwrap_or("");
    let end =
        rest.find(|sign: char| sign.is_whitespace() || matches!(sign, '/' | '>' | '<')).unwrap_or(rest.len());
    &rest[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(source: &str) -> String {
        make_safe(source, false).expect("within the limits")
    }

    fn book(source: &str) -> String {
        make_safe(source, true).expect("within the limits")
    }

    #[test]
    fn an_ordinary_page_comes_through_as_it_is() {
        let page =
            "<!DOCTYPE html><html lang=en><body class=\"a > b\"><p>One &amp; two<br>three</p></body></html>";
        assert_eq!(web(page), page);
    }

    #[test]
    fn scripts_styles_comments_and_drawings_go() {
        assert_eq!(
            web(
                "a<script>if (a<b) '</p>'</SCRIPT >b<style>p{}</style><!-- <p> -->c<svg><path/><text>x</text></svg>d"
            ),
            "abcd"
        );
        assert_eq!(web("a<!-- never closed <p>b"), "a");
        assert_eq!(web("a<svg>b"), "ab", "a drawing that never ends does not take the page with it");
    }

    #[test]
    fn what_a_page_says_about_itself_stays() {
        let page = "<script type=\"application/ld+json\">{\"@type\":\"Article\"}</script>";
        assert_eq!(web(page), page);
    }

    #[test]
    fn the_short_form_of_xhtml_is_written_out_in_books_only() {
        assert_eq!(book("<p><a id=\"p1\"/>One<br/>two<title/></p>"), "<p><a id=\"p1\"></a>One<br>two</p>");
        assert_eq!(web("<div/>One"), "<div>One", "to a browser the slash says nothing");
    }

    #[test]
    fn a_section_of_plain_characters_is_text() {
        assert_eq!(book("<p><![CDATA[a < b]]></p>"), "<p>a &lt; b</p>");
    }

    #[test]
    fn a_pile_of_open_tags_is_kept_low_and_its_text_stays() {
        let deep = format!("{}text{}<p>after</p>", "<div>".repeat(5000), "</div>".repeat(5000));
        let safe = web(&deep);
        assert_eq!(safe.matches("<div>").count(), HTML_DEPTH);
        assert_eq!(safe.matches("</div>").count(), HTML_DEPTH);
        assert!(safe.contains("text") && safe.ends_with("<p>after</p>"));
        assert_eq!(web(&"<b><i>".repeat(500)).matches('<').count(), HTML_FORMATTING_DEPTH);
    }

    #[test]
    fn a_tag_with_hundreds_of_attributes_loses_them() {
        let many: String = (0..1000).map(|n| format!(" a{n}=1")).collect();
        assert_eq!(web(&format!("<p{many}>One</p>")), "<p>One</p>");
    }

    #[test]
    fn too_many_tags_are_refused() {
        let error = make_safe(&"<br>".repeat(HTML_TAGS + 1), false).expect_err("over the limit");
        assert!(matches!(error, IngestError::TooLarge(_)), "{error:?}");
    }

    #[test]
    fn broken_ends_do_not_panic() {
        for source in [
            "<",
            "<a",
            "<a href=\"",
            "</",
            "</a",
            "<!",
            "<!-",
            "<?",
            "a < b",
            "<\u{e9}>",
            "<p\u{e9} x=\u{e9}>\u{e9}",
            "<![CDATA[",
            "<title>x",
        ] {
            let _ = make_safe(source, true);
            let _ = make_safe(source, false);
        }
    }
}
