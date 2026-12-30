//! In what pieces each engine is given a text. Measured in docs/results/helper.md.
//!
//! - **Ming** gets sentences together, up to 130 letters. It leaves out words now and then, and the more the
//!   longer its pieces are. What is behind the voice, a hum and the sound of the room, changes a little from
//!   piece to piece. That was heard and found the lesser evil. A piece never reaches into the next paragraph.
//! - **Qwen** gets a paragraph at a time. Over a whole page it speaks faster and faster.

use std::ops::Range;

use readaloud_core::text::Passage;

use crate::EngineKind;

/// How long the pieces are, in letters.
struct Limits {
    /// Sentences are put together up to this.
    together: usize,
    /// A sentence by itself is cut only if it is longer than this.
    alone: usize,
}

const MING: Limits = Limits { together: 130, alone: 160 };
/// A longer paragraph is cut between two of its sentences: at most a minute at a time.
const QWEN: Limits = Limits { together: 900, alone: 900 };

/// Whether sentences that have so many letters together are said in one go. One by itself always is, however
/// long it is, but in several [`pieces`].
pub fn go_together(engine: EngineKind, letters: usize) -> bool {
    letters <= limits(engine).together
}

fn limits(engine: EngineKind) -> Limits {
    match engine {
        EngineKind::Ming => MING,
        EngineKind::Qwen => QWEN,
    }
}

/// The pieces of `text`, by their places in it, in bytes. None is empty, and together they have all of it
/// but white space.
pub fn pieces(engine: EngineKind, text: &str) -> Vec<Range<usize>> {
    let Limits { together, alone } = limits(engine);
    let passage = Passage::from_plain_text(text, "en");
    let mut pieces: Vec<Range<usize>> = Vec::new();
    let mut paragraph = None;
    for sentence in passage.sentences() {
        let goes_on = paragraph == Some(sentence.paragraph);
        paragraph = Some(sentence.paragraph);
        match pieces.last_mut() {
            Some(piece) if goes_on && letters(&text[piece.start..sentence.range.end]) <= together => {
                piece.end = sentence.range.end;
            }
            _ => pieces.extend(cut(text, sentence.range.clone(), alone)),
        }
    }
    pieces
}

/// What the engine is handed for a piece: its words with one space between them. Ming gets the quotation marks
/// that books are printed with: a straight one behind a short word is said with it now and then, and `"Well,"`
/// was "Melon" in all of its voices.
pub fn said(engine: EngineKind, piece: &str) -> String {
    let line = piece.split_whitespace().collect::<Vec<_>>().join(" ");
    match engine {
        EngineKind::Ming => as_printed(&line),
        EngineKind::Qwen => line,
    }
}

fn as_printed(line: &str) -> String {
    let mut before = ' ';
    let mark = |mark: char| {
        let opens = before.is_whitespace() || matches!(before, '(' | '[' | '—' | '–');
        before = mark;
        match mark {
            '"' if opens => '“',
            '"' => '”',
            other => other,
        }
    };
    line.chars().map(mark).collect()
}

/// A sentence that is too long by itself, cut after the last comma or the like that leaves a piece of the
/// right length, else between two words, else anywhere.
fn cut(text: &str, sentence: Range<usize>, most: usize) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut rest = sentence;
    while letters(&text[rest.clone()]) > most {
        let within = text[rest.clone()].char_indices().nth(most).map_or(rest.len(), |(at, _)| at);
        let part = &text[rest.start..rest.start + within];
        // Not right at the beginning, where a cut would leave a word or two by themselves.
        let after = |marks: &[char]| part.rfind(marks).filter(|at| *at > within / 4);
        let mark =
            after(&[',', ';', ':', '—', '–']).and_then(|at| Some(at + part[at..].chars().next()?.len_utf8()));
        let end = rest.start + mark.or_else(|| after(&[' ', '\n', '\t'])).unwrap_or(within);
        pieces.push(rest.start..end);
        rest.start = end + (text[end..rest.end].len() - text[end..rest.end].trim_start().len());
    }
    if !rest.is_empty() {
        pieces.push(rest);
    }
    pieces
}

fn letters(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut_up(engine: EngineKind, text: &str) -> Vec<&str> {
        pieces(engine, text).into_iter().map(|piece| &text[piece]).collect()
    }

    /// Everything that is no white space is in one piece, once and in its order.
    fn has_all(engine: EngineKind, text: &str) {
        let joined: String = cut_up(engine, text).concat();
        let bare = |text: &str| text.split_whitespace().collect::<String>();
        assert_eq!(bare(&joined), bare(text));
    }

    #[test]
    fn ming_gets_sentences_together_and_no_paragraph_with_the_next() {
        let sentence = "It was a quiet evening in the harbour, and nobody was about. ";
        let paragraph = sentence.repeat(5);
        let text = format!("{}\n\nHe waited.", paragraph.trim());
        let pieces = cut_up(EngineKind::Ming, &text);
        // Two of these are 121 letters, and three 182.
        assert_eq!(pieces.iter().map(|piece| piece.len()).collect::<Vec<_>>(), [121, 121, 60, 10]);
        assert!(pieces.iter().all(|piece| piece.ends_with('.')));
        has_all(EngineKind::Ming, &text);
    }

    #[test]
    fn a_long_sentence_is_cut_where_there_is_a_comma_and_one_that_is_not_too_long_is_not() {
        let text = format!("{}, {}.", ["word"; 20].join(" "), ["other"; 20].join(" "));
        let pieces = cut_up(EngineKind::Ming, &text);
        assert_eq!(pieces.len(), 2);
        assert!(pieces[0].ends_with("word,") && pieces[1].starts_with("other"));
        has_all(EngineKind::Ming, &text);

        let whole = format!("{}, {}.", ["word"; 15].join(" "), ["other"; 13].join(" "));
        assert_eq!((letters(&whole), cut_up(EngineKind::Ming, &whole).len()), (154, 1));
    }

    #[test]
    fn without_one_it_is_cut_between_words_and_a_word_without_end_anywhere() {
        let words = ["naïve"; 100].join(" ");
        assert!(
            cut_up(EngineKind::Ming, &words).iter().all(|piece| piece.split(' ').all(|word| word == "naïve"))
        );
        has_all(EngineKind::Ming, &words);
        let endless = "é".repeat(500);
        let pieces = cut_up(EngineKind::Ming, &endless);
        assert_eq!(pieces.iter().map(|piece| letters(piece)).collect::<Vec<_>>(), [160, 160, 160, 20]);
        // A comma right at the beginning is no place to cut.
        let early = format!("Oh, {}", ["word"; 80].join(" "));
        assert!(cut_up(EngineKind::Ming, &early)[0].len() > 100);
    }

    #[test]
    fn qwen_gets_paragraphs() {
        let sentence = "It was a quiet evening in the harbour, and nobody was about. ";
        let text = format!("{}\n\n{}\n\nHe waited.", sentence.repeat(10), sentence.repeat(20));
        let lengths: Vec<_> = cut_up(EngineKind::Qwen, &text).iter().map(|piece| piece.len()).collect();
        assert_eq!(lengths, [609, 853, 365, 10]);
        has_all(EngineKind::Qwen, &text);
    }

    #[test]
    fn nothing_has_no_pieces() {
        for engine in [EngineKind::Ming, EngineKind::Qwen] {
            assert!(pieces(engine, " \n\n ").is_empty());
        }
    }

    #[test]
    fn it_is_said_in_one_line() {
        assert_eq!(said(EngineKind::Qwen, " one\n  \"two\"\tthree "), "one \"two\" three");
    }

    #[test]
    fn ming_is_handed_quotation_marks_as_in_print() {
        let said = |text| said(EngineKind::Ming, text);
        assert_eq!(said("\"Well,\" she said, \"it's late.\""), "“Well,” she said, “it's late.”");
        assert_eq!(
            said("He left (\"for good\")—\"or so,\" they say."),
            "He left (“for good”)—“or so,” they say."
        );
        assert_eq!(said("“Well,” she said."), "“Well,” she said.");
    }
}
