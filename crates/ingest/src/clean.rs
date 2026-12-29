//! Cleaning that every format goes through: what is on the page for the eye, and nothing
//! a voice could say, goes out.
//!
//! How something is *spoken* (numbers, abbreviations, addresses) is left alone.

use unicode_normalization::UnicodeNormalization;

/// One paragraph or heading, cleaned: characters as in [`characters`], runs of white space
/// as one space, none at the ends, and none left in front of a full stop or comma by a
/// footnote mark that was taken out.
pub fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in characters(text).split_whitespace() {
        let closes = word.chars().all(|sign| matches!(sign, '.' | ',' | ';' | ':' | '!' | '?'));
        if !out.is_empty() && !closes {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// The characters of a text, cleaned, with its white space and line breaks where they were:
///
/// - soft hyphens, zero-width characters, direction marks, control characters, private-use
///   characters (icon fonts) and replacement characters go;
/// - ligature characters become their letters, and odd hyphens the plain one;
/// - every kind of space becomes a plain space, every kind of line end `\n`;
/// - what is left is composed (NFC).
pub fn characters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before = '\0';
    for sign in text.chars() {
        match sign {
            '\n' if before == '\r' => {}
            '\r' | '\n' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => out.push('\n'),
            '\t' => out.push('\t'),
            '\u{fb00}' => out.push_str("ff"),
            '\u{fb01}' => out.push_str("fi"),
            '\u{fb02}' => out.push_str("fl"),
            '\u{fb03}' => out.push_str("ffi"),
            '\u{fb04}' => out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => out.push_str("st"),
            '\u{2010}' | '\u{2011}' => out.push('-'),
            _ if is_unspoken(sign) => {}
            _ if sign.is_whitespace() => out.push(' '),
            _ => out.push(sign),
        }
        before = sign;
    }
    if out.is_ascii() { out } else { out.nfc().collect() }
}

/// Characters that are there for a screen, or for a program, and say nothing.
fn is_unspoken(sign: char) -> bool {
    sign.is_control()
        || matches!(sign,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{180b}'..='\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffd}' | '\u{e000}'..='\u{f8ff}' | '\u{e0000}'..='\u{10ffff}')
}

/// A digit or sign as the small raised character for it, so that 10 and a raised 6 are not
/// read as 106. What has none stays as it is.
pub fn raised(sign: char) -> char {
    match sign {
        '0' => '\u{2070}',
        '1' => '\u{b9}',
        '2' => '\u{b2}',
        '3' => '\u{b3}',
        '4'..='9' => char::from_u32(0x2070 + u32::from(sign) - u32::from('0')).unwrap_or(sign),
        '-' | '\u{2212}' => '\u{207b}',
        '+' => '\u{207a}',
        _ => sign,
    }
}

/// True when there is something to say in it: a letter or a digit. Rows of stars, rules
/// and stray punctuation have none.
pub fn has_words(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// The text ending as a sentence does. An entry of a list or a row of a table has no full
/// stop of its own, and without one the voice does not come to rest between two of them.
pub fn as_sentence(mut text: String) -> String {
    if ["; and", "; or", ", and", ", or"].iter().any(|open| text.ends_with(open)) {
        // The next entry goes on with it.
        return text;
    }
    let closing = ['"', '\'', '\u{201d}', '\u{2019}', ')', ']', '\u{bb}'];
    let last = text.trim_end_matches(closing).chars().next_back();
    if last.is_some_and(|sign| !matches!(sign, '.' | '!' | '?' | ':' | ';' | ',' | '\u{2026}' | '\u{3002}')) {
        text.push('.');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_hyphens_and_zero_width_characters_go() {
        assert_eq!(tidy("ex\u{ad}am\u{200b}ple\u{feff} wo\u{2060}rd\u{200d}"), "example word");
        assert_eq!(tidy("left\u{200e}\u{202a} to right\u{202c}"), "left to right");
    }

    #[test]
    fn ligature_characters_become_letters() {
        assert_eq!(
            tidy("e\u{fb03}cient \u{fb01}re \u{fb02}ow o\u{fb00} wa\u{fb04}e \u{fb06}op"),
            "efficient fire flow off waffle stop"
        );
        assert_eq!(tidy("\u{c6}sop's \u{153}uvre"), "\u{c6}sop's \u{153}uvre", "letters of their own stay");
    }

    #[test]
    fn odd_spaces_become_plain_ones_and_runs_become_one() {
        assert_eq!(tidy("  a\u{a0}b\u{2009}c\u{3000}\u{202f}d \t\r\n e  "), "a b c d e");
    }

    #[test]
    fn control_and_private_use_characters_go() {
        assert_eq!(tidy("a\u{0}b\u{7}c\u{9b}d \u{f0b7}\u{e000}e\u{fffd}\u{fffc}"), "abcd e");
    }

    #[test]
    fn letters_and_their_accents_are_composed() {
        assert_eq!(tidy("cafe\u{301} A\u{30a}"), "caf\u{e9} \u{c5}");
        assert_eq!(tidy("x\u{b2} \u{bd}"), "x\u{b2} \u{bd}", "what changes the meaning is left as it is");
    }

    #[test]
    fn odd_hyphens_become_the_plain_one() {
        assert_eq!(tidy("well\u{2010}known re\u{2011}enter 1\u{2013}2"), "well-known re-enter 1\u{2013}2");
    }

    #[test]
    fn a_space_left_in_front_of_a_full_stop_goes() {
        assert_eq!(tidy("the sea . And , then"), "the sea. And, then");
        assert_eq!(tidy("about .NET and .5"), "about .NET and .5");
    }

    #[test]
    fn line_ends_of_every_kind_are_kept_as_one_kind() {
        assert_eq!(characters("a\r\nb\rc\u{2028}d\u{c}e"), "a\nb\nc\nd\ne");
    }

    #[test]
    fn raised_digits_are_characters_of_their_own() {
        assert_eq!(
            "-1234567890x".chars().map(raised).collect::<String>(),
            "\u{207b}\u{b9}\u{b2}\u{b3}\u{2074}\u{2075}\u{2076}\u{2077}\u{2078}\u{2079}\u{2070}x"
        );
    }

    #[test]
    fn a_row_of_stars_has_no_words() {
        assert!(!has_words("* * * \u{2014} ***"));
        assert!(has_words("* 3"));
        assert!(has_words("\u{6771}\u{4eac}"));
    }

    #[test]
    fn an_entry_of_a_list_gets_a_full_stop_unless_it_ends_already() {
        assert_eq!(as_sentence("Milk".into()), "Milk.");
        assert_eq!(as_sentence("Milk?".into()), "Milk?");
        assert_eq!(as_sentence("He said \u{201c}milk.\u{201d}".into()), "He said \u{201c}milk.\u{201d}");
        assert_eq!(as_sentence("Milk (whole)".into()), "Milk (whole).");
        assert_eq!(as_sentence("the lamp; and".into()), "the lamp; and");
        assert_eq!(as_sentence(String::new()), "");
    }
}
