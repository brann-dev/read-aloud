//! A sentence as the rules look at it: small letters, the kind of each word, and which words are
//! somebody's speech.

use misaki_rs::MToken;

pub(super) struct Sentence {
    words: Vec<Seen>,
    /// The words of each part, in their order. What the writer says is one part however much is
    /// quoted in between, and so is each quotation; and each ends with its sentence.
    parts: Vec<Vec<usize>>,
    /// For each token its word, unless it is only white space.
    of_token: Vec<Option<usize>>,
}

struct Seen {
    /// In small letters and with straight apostrophes.
    word: String,
    is_capital: bool,
    /// The phonemizer's name for the kind of word: `NN`, `VBD`.
    kind: String,
    /// Its part, and its place there.
    part: usize,
    row: usize,
    is_quoted: bool,
    /// Whether the end of a quotation stands right before it.
    follows_quotation: bool,
}

impl Sentence {
    pub(super) fn new(tokens: &[MToken]) -> Self {
        let mut sentence = Self { words: Vec::new(), parts: vec![Vec::new()], of_token: Vec::new() };
        // Where the writer goes on, and where somebody who is quoted does.
        let (mut writer, mut quoted) = (0, None);
        let mut follows_quotation = false;
        for token in tokens {
            let sounds = token.phonemes.as_deref();
            let (begins, ends) = (sounds == Some("\u{201c}"), sounds == Some("\u{201d}"));
            if begins || ends || token.text.trim().is_empty() {
                sentence.of_token.push(None);
                if begins || ends {
                    quoted = begins.then(|| sentence.begin_part());
                    follows_quotation = ends;
                }
                continue;
            }
            let part = quoted.unwrap_or(writer);
            sentence.of_token.push(Some(sentence.words.len()));
            sentence.words.push(Seen {
                word: token.text.to_lowercase().replace('\u{2019}', "'"),
                is_capital: token.text.starts_with(char::is_uppercase),
                kind: token.tag.clone(),
                part,
                row: sentence.parts[part].len(),
                is_quoted: quoted.is_some(),
                follows_quotation: std::mem::take(&mut follows_quotation),
            });
            sentence.parts[part].push(sentence.words.len() - 1);
            if token.tag == "." {
                let next = sentence.begin_part();
                if quoted.is_some() { quoted = Some(next) } else { writer = next }
            }
        }
        sentence
    }

    fn begin_part(&mut self) -> usize {
        self.parts.push(Vec::new());
        self.parts.len() - 1
    }
}

/// A word of the sentence, and what stands around it. Places are counted from it: -1 is the word or
/// mark before it. Where the sentence, or the quotation the word is in, has ended, there is nothing.
#[derive(Clone, Copy)]
pub(super) struct Look<'a> {
    sentence: &'a Sentence,
    seen: &'a Seen,
}

impl<'a> Look<'a> {
    /// `None` for white space.
    pub(super) fn new(sentence: &'a Sentence, token: usize) -> Option<Self> {
        let at = (*sentence.of_token.get(token)?)?;
        Some(Self { sentence, seen: &sentence.words[at] })
    }

    fn seen(&self, place: isize) -> Option<&'a Seen> {
        let part = &self.sentence.parts[self.seen.part];
        part.get(self.seen.row.checked_add_signed(place)?).map(|at| &self.sentence.words[*at])
    }

    pub(super) fn word(&self) -> &'a str {
        self.at(0)
    }

    pub(super) fn kind(&self) -> &'a str {
        self.kind_at(0)
    }

    pub(super) fn is_capital(&self) -> bool {
        self.is_capital_at(0)
    }

    /// The word there, or nothing.
    pub(super) fn at(&self, place: isize) -> &'a str {
        self.seen(place).map_or("", |seen| seen.word.as_str())
    }

    pub(super) fn kind_at(&self, place: isize) -> &'a str {
        self.seen(place).map_or("", |seen| seen.kind.as_str())
    }

    pub(super) fn is_capital_at(&self, place: isize) -> bool {
        self.seen(place).is_some_and(|seen| seen.is_capital)
    }

    pub(super) fn before(&self, words: &[&str]) -> bool {
        words.contains(&self.at(-1))
    }

    pub(super) fn after(&self, words: &[&str]) -> bool {
        words.contains(&self.at(1))
    }

    /// Whether one of these is among so many words before it.
    pub(super) fn before_within(&self, reach: isize, words: &[&str]) -> bool {
        (1..=reach).any(|place| words.contains(&self.at(-place)))
    }

    /// Or after it.
    pub(super) fn after_within(&self, reach: isize, words: &[&str]) -> bool {
        (1..=reach).any(|place| words.contains(&self.at(place)))
    }

    /// Or on either side.
    pub(super) fn near(&self, reach: isize, words: &[&str]) -> bool {
        self.before_within(reach, words) || self.after_within(reach, words)
    }

    /// Whether it is the first word of the sentence or of what somebody says.
    pub(super) fn is_first(&self) -> bool {
        self.kind_at(-1).is_empty() || self.at(-1) == ":"
    }

    /// Whether the sentence, or a part of it, is over after this word.
    pub(super) fn ends(&self) -> bool {
        self.kind_at(1).is_empty() || is_mark(self.kind_at(1))
    }

    /// Whether what somebody says, or what is written somewhere, ends right before it.
    pub(super) fn follows_quotation(&self) -> bool {
        self.seen.follows_quotation
    }

    /// Whether it is somebody's speech.
    pub(super) fn is_quoted(&self) -> bool {
        self.seen.is_quoted
    }

    /// The first place before it that `skip` does not pass over.
    pub(super) fn back_over(&self, skip: impl Fn(&Self, isize) -> bool) -> isize {
        self.back_from(0, skip)
    }

    /// The same from another place on.
    pub(super) fn back_from(&self, place: isize, skip: impl Fn(&Self, isize) -> bool) -> isize {
        let mut place = place - 1;
        while !self.kind_at(place).is_empty() && skip(self, place) {
            place -= 1;
        }
        place
    }

    /// Whether a word of this kind stands before it.
    pub(super) fn has_before(&self, kind: &str) -> bool {
        self.kind_at(self.back_over(|look, place| look.kind_at(place) != kind)) == kind
    }

    /// Whether a verb with a tense stands in the same part of the sentence, so that this is not
    /// its verb.
    pub(super) fn has_another_verb(&self) -> bool {
        let is_verb = |place: isize| matches!(self.kind_at(place), "VBD" | "VBP" | "VBZ" | "MD");
        let ends_part = |place: isize| {
            let kind = self.kind_at(place);
            kind.is_empty() || is_mark(kind) || matches!(kind, "CC" | "WDT" | "WP" | "WRB") || {
                kind == "IN" && BEGINS_CLAUSE.contains(&self.at(place))
            }
        };
        let to_the_left = (1..).map(|place| -place).take_while(|place| !ends_part(*place)).any(is_verb);
        to_the_left || (1..).take_while(|place| !ends_part(*place)).any(is_verb)
    }
}

/// Words that begin a part of a sentence with a verb of its own.
const BEGINS_CLAUSE: &[&str] = &[
    "after", "although", "as", "because", "before", "if", "once", "since", "than", "that", "though", "till",
    "unless", "until", "whereas", "whether", "while",
];

pub(super) fn is_mark(kind: &str) -> bool {
    matches!(kind, "." | "," | ":" | "-LRB-" | "-RRB-" | "NFP")
}

pub(super) fn is_noun(kind: &str) -> bool {
    kind.starts_with("NN")
}

/// A word that a noun follows, sooner or later: "the", "her", "this".
pub(super) fn is_article(kind: &str) -> bool {
    matches!(kind, "DT" | "PRP$" | "PDT" | "WP$" | "POS")
}

pub(super) const BE: &[&str] = &[
    "am", "are", "be", "been", "being", "is", "was", "were", "isn't", "aren't", "wasn't", "weren't", "i'm",
    "he's", "she's", "it's", "we're", "you're", "they're", "that's", "ain't",
];
pub(super) const GET: &[&str] = &["get", "gets", "getting", "got", "gotten"];
pub(super) const HAVE: &[&str] = &[
    "have",
    "has",
    "had",
    "having",
    "haven't",
    "hasn't",
    "hadn't",
    "i've",
    "you've",
    "we've",
    "they've",
    "who've",
    "could've",
    "should've",
    "would've",
    "might've",
    "must've",
];
