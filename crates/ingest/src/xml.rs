//! XML, read as a row of tags and texts.
//!
//! No tree is built and no entity is ever expanded beyond the five that XML itself has and
//! numbered characters: one that a file declares, inside it or at an address, reads as
//! nothing. So a file can neither fetch anything nor grow while it is read.

use std::borrow::Cow;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::IngestError;

pub enum Token<'a> {
    Start(Start<'a>),
    /// The name of the element that ends, without its prefix. `<a/>` starts and ends.
    End(String),
    Text(Cow<'a, str>),
}

pub struct Start<'a> {
    /// Without its prefix: files choose those freely.
    pub name: String,
    tag: BytesStart<'a>,
}

impl Start<'_> {
    /// The value of an attribute, by its name without a prefix.
    pub fn attribute(&self, name: &str) -> Option<String> {
        // The check for attributes given twice compares each with all others.
        self.tag.attributes().with_checks(false).flatten().find_map(|attribute| {
            (attribute.key.local_name().as_ref() == name).then(|| {
                match attribute.normalized_value(XmlVersion::Implicit1_0) {
                    Ok(value) => value.into_owned(),
                    Err(_) => attribute.value.to_string(),
                }
            })
        })
    }
}

pub struct Xml<'a> {
    reader: Reader<&'a [u8]>,
    /// Which file it is, for an error.
    what: &'a str,
}

impl<'a> Xml<'a> {
    pub fn new(source: &'a str, what: &'a str) -> Self {
        let mut reader = Reader::from_str(source);
        let config = reader.config_mut();
        config.expand_empty_elements = true;
        // Forgiven, as the programs that show these files forgive them.
        config.allow_dangling_amp = true;
        config.allow_unmatched_ends = true;
        config.check_end_names = false;
        Self { reader, what }
    }

    /// The next tag or text, or `None` at the end.
    pub fn next(&mut self) -> Result<Option<Token<'a>>, IngestError> {
        loop {
            let event = self.reader.read_event().map_err(|error| {
                IngestError::Damaged(format!(
                    "{} at byte {}: {error}",
                    self.what,
                    self.reader.error_position()
                ))
            })?;
            return Ok(Some(match event {
                Event::Eof => return Ok(None),
                Event::Start(tag) | Event::Empty(tag) => {
                    Token::Start(Start { name: tag.local_name().as_ref().to_string(), tag })
                }
                Event::End(tag) => Token::End(tag.local_name().as_ref().to_string()),
                Event::Text(text) => Token::Text(text.into_inner()),
                Event::CData(text) => Token::Text(text.into_inner()),
                Event::GeneralRef(reference) => Token::Text(match reference.resolve_char_ref() {
                    Ok(Some(sign)) => sign.to_string().into(),
                    _ => match reference.into_inner().as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        "nbsp" => " ".into(),
                        _ => continue,
                    },
                }),
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => continue,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(source: &str) -> Result<String, IngestError> {
        let mut xml = Xml::new(source, "a test");
        let mut all = String::new();
        while let Some(token) = xml.next()? {
            if let Token::Text(text) = token {
                all.push_str(&text);
            }
        }
        Ok(all)
    }

    #[test]
    fn entities_that_a_file_declares_are_never_expanded() {
        let bomb = "<!DOCTYPE t [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;\"><!ENTITY f SYSTEM \"file:///etc/passwd\">]><t>x&b;&f;&amp;&#65;y</t>";
        assert_eq!(texts(bomb).expect("well formed"), "x&Ay");
    }

    #[test]
    fn a_stray_ampersand_is_forgiven() {
        assert_eq!(texts("<t>Salt & pepper</t>").expect("forgiven"), "Salt & pepper");
    }

    #[test]
    fn attributes_are_found_without_their_prefix() {
        let mut xml = Xml::new("<w:p w:val=\"a &amp; b\" other='c'/>", "a test");
        let Ok(Some(Token::Start(start))) = xml.next() else { panic!("a tag") };
        assert_eq!(start.name, "p");
        assert_eq!(start.attribute("val").as_deref(), Some("a & b"));
        assert_eq!(start.attribute("missing"), None);
        assert!(matches!(xml.next(), Ok(Some(Token::End(name))) if name == "p"));
        assert!(matches!(xml.next(), Ok(None)));
    }

    #[test]
    fn a_file_cut_off_in_a_tag_is_damaged() {
        assert!(matches!(texts("<t>One <p"), Err(IngestError::Damaged(_))));
    }
}
