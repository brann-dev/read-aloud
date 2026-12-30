//! "Read", said "reed" or "red". Nothing but the rest of the sentence tells the present from the
//! past: the words in front of it, who reads, the other verbs, and the words for a time.

use super::Way;
use super::seen::{BE, GET, HAVE, Look, is_mark, is_noun};

const REED: Way = ("ɹˈid", "ɹˈiːd");
const RED: Way = ("ɹˈɛd", "ɹˈɛd");

pub(super) fn read(look: &Look<'_>) -> Option<Way> {
    let place = look.back_over(is_passed_over);
    let (word, kind) = (look.at(place), look.kind_at(place));

    // "A book read by millions", "Read by candlelight, the letter seemed kinder". Not "They read by
    // the fire", which has somebody who does it.
    if look.at(1) == "by" && (is_noun(kind) || kind.is_empty() || is_mark(kind)) {
        return Some(RED);
    }
    if look.follows_quotation() {
        return Some(RED); // "No entry," read the sign.
    }
    // "Read it again", and "(read the last page first)".
    if look.is_first() || kind.is_empty() || look.kind_at(-1) == "-LRB-" {
        return Some(if look.before(&["once"]) { RED } else { REED });
    }
    if let Some(way) = after_a_helper(look, place) {
        return Some(way);
    }
    if look.before(&["first"]) && kind != "DT" {
        return Some(RED); // "When I first read it."
    }
    let quality = look.back_from(place + 1, |look, place| {
        look.kind_at(place).starts_with("JJ") || matches!(look.at(place), "," | "and")
    });
    if matches!(look.at(quality), "a" | "an" | "another") && !is_somebody(look, place) {
        // "A read", "a long, quiet read", and "a widely read paper".
        return Some(if look.kind_at(-1).starts_with("RB") { RED } else { REED });
    }
    if ARTICLES.contains(&word) || kind == "POS" {
        return Some(if place < -1 { RED } else { REED }); // "The most widely read paper."
    }
    if kind == "CC" || is_mark(kind) {
        return Some(with_the_verb_before(look, place));
    }
    let reader = Reader::find(look, place)?;
    let before = look.back_from(reader.begins, is_passed_over);
    if let Some(way) = after_a_helper(look, before) {
        return Some(way); // "Have you read it?", "What did he read?"
    }
    if LETS.contains(&look.at(before)) && !reader.is_he {
        return Some(REED); // "She made him read it", "We heard her read".
    }
    Some(match reader.who {
        // Of one person it is "he reads" now, so that "he read" can only be the past.
        Who::One => RED,
        Who::Speaker | Who::Many | Who::They => time(look, &reader),
    })
}

/// "The latter read it": a quality that stands for whoever has it.
fn is_somebody(look: &Look<'_>, place: isize) -> bool {
    !look.kind_at(place).starts_with("JJ") || matches!(look.at(place), "former" | "latter" | "other")
}

/// Adverbs and the like, that stand between the word that decides and "read". "Don't" is one word
/// to the phonemizer, and an adverb; and "you had better read it" is not "you had read it".
fn is_passed_over(look: &Look<'_>, place: isize) -> bool {
    let (word, kind) = (look.at(place), look.kind_at(place));
    if word.ends_with("n't") || word == "better" {
        return false;
    }
    let is_among = matches!(word, "all" | "both" | "each" | "ever" | "never" | "just" | "then")
        && matches!(look.kind_at(place - 1), "PRP" | "NNS" | "NNPS" | "NNP" | "RB" | "CC");
    matches!(kind, "RB" | "RBR" | "RBS") || is_among
}

/// "Will read", "did not read", "to read"; and "has read", "was read".
fn after_a_helper(look: &Look<'_>, place: isize) -> Option<Way> {
    let (word, kind) = (look.at(place), look.kind_at(place));
    if HAVE.contains(&word) || BE.contains(&word) || GET.contains(&word) || word.ends_with("'ve") {
        return Some(RED);
    }
    if kind == "MD" || word == "to" || DO.contains(&word) || word.ends_with("'ll") {
        return Some(REED);
    }
    if word.ends_with("'d") {
        // "He'd read it before", unless it is short for "would".
        let would = look.near(12, &["if", "rather", "better", "sooner", "gladly"]);
        return Some(if would { REED } else { RED });
    }
    matches!(word, "let's" | "please" | "better").then_some(REED)
}

/// In a row of things that somebody does, it has the time of the one before it: "He sat down and
/// read", "We could stay at home and read".
fn with_the_verb_before(look: &Look<'_>, place: isize) -> Way {
    // "My sister, who hates books, read it twice": what is between two commas stands aside.
    if look.kind_at(place) == "," {
        let comma = look.back_from(place - 1, |look, place| look.kind_at(place) != ",");
        let mut aside = (comma + 1..place).map(|place| look.kind_at(place));
        let is_aside = matches!(look.kind_at(comma + 1), "WP" | "WDT")
            || !aside.any(|kind| kind.starts_with('V') && kind != "VBN" && kind != "VBG");
        if look.kind_at(comma) == ","
            && is_aside
            && let Some(reader) = Reader::find(look, comma - 1)
        {
            return if reader.who == Who::One { RED } else { time(look, &reader) };
        }
    }
    // "Here it is; read it yourself."
    if look.at(place) == ";" && look.is_quoted() {
        return REED;
    }
    // "He did nothing but read."
    if look.at(place) == "but" && look.before_within(5, &["nothing", "anything"]) {
        return REED;
    }
    let mut verb = place - 1;
    while !look.kind_at(verb).is_empty() {
        match look.kind_at(verb) {
            "VBD" | "VBN" => return RED,
            "VBP" | "MD" => return REED,
            // "He wanted to sleep but read on", "He told us to go home, and read the letter". In
            // "He wanted to eat, drink and read" there are more than two of them.
            "VB" if look.kind_at(verb - 1) == "TO"
                && look.at(verb - 2) != "used"
                && stands_apart(look, place) =>
            {
                let mut before =
                    (1..).map(|step| look.kind_at(verb - step)).take_while(|kind| !kind.is_empty());
                return if before.any(|kind| kind == "VBD") { RED } else { REED };
            }
            "VB" => return REED,
            _ => verb -= 1,
        }
    }
    REED
}

/// Whether "and" or "but" joins what is before it as a whole, and not only its last word.
fn stands_apart(look: &Look<'_>, place: isize) -> bool {
    matches!(look.at(place), "but" | "yet") || (look.kind_at(place) == "CC" && look.kind_at(place - 1) == ",")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    /// "He", "my father", "nobody".
    One,
    /// "I", "we".
    Speaker,
    They,
    /// "You", and more than one of anything: "people", "my brothers".
    Many,
}

/// Who reads.
struct Reader {
    who: Who,
    /// It is "he" and not "him", so that nobody made him.
    is_he: bool,
    /// The place of the first of the words for them.
    begins: isize,
}

impl Reader {
    /// `place` is that of the last of the words for them.
    fn find(look: &Look<'_>, place: isize) -> Option<Self> {
        let (word, kind) = (look.at(place), look.kind_at(place));
        let is_he = matches!(word, "i" | "we" | "they" | "he" | "she" | "ye" | "thou");
        let reader = |who| Some(Self { who, is_he, begins: place });
        match word {
            "i" | "we" => return reader(Who::Speaker),
            "they" => return reader(Who::They),
            "you" | "ye" | "thou" => return reader(Who::Many),
            // "The man who read it", "people who read".
            "who" | "which" | "that" if kind != "DT" => {
                let before = if look.kind_at(place - 1) == "," { place - 2 } else { place - 1 };
                let who = Self::find(look, before).map_or(Who::One, |reader| reader.who);
                return Some(Self { who, is_he: true, begins: place });
            }
            _ if MANY.contains(&word) => return reader(Who::Many),
            _ if kind.starts_with("JJ") && is_somebody(look, place) => return reader(Who::One),
            _ => {}
        }
        if !is_noun(kind) {
            // "Him", "her", "us", "them"; "each of us read", "two of them read".
            let is_part = look.at(place - 1) == "of";
            return match kind {
                "PRP" | "PRP$" if is_part => Self::find(look, place - 2),
                "PRP" | "PRP$" | "DT" | "WP" => {
                    reader(if matches!(word, "them" | "us" | "me") { Who::Many } else { Who::One })
                }
                "CD" => reader(Who::Many),
                _ => None,
            };
        }
        // "The two old men in the corner": to its first word, and by what is before "in".
        let mut begins = place;
        while matches!(look.kind_at(begins - 1), "JJ" | "JJR" | "JJS" | "CD" | "POS" | "PRP$" | "DT" | "PDT")
            || is_noun(look.kind_at(begins - 1))
        {
            begins -= 1;
            if ARTICLES.contains(&look.at(begins)) && look.kind_at(begins - 1) != "PDT" {
                break;
            }
        }
        let before = look.at(begins - 1);
        let head = (look.kind_at(begins - 1) == "IN")
            .then(|| Self::find(look, begins - 2))
            .flatten()
            .filter(|_| before == "of" || JOINED.contains(&before));
        if let Some(head) = head {
            // "A group of students" is many, "the captain of the ship" is one.
            let is_many = kind == "NNS" && GROUPS.contains(&look.at(begins - 2));
            return Some(if is_many { Self { who: Who::Many, ..head } } else { head });
        }
        let is_many = matches!(kind, "NNS" | "NNPS")
            || (before == "and" && (is_noun(look.kind_at(begins - 2)) || look.kind_at(begins - 2) == "PRP"));
        Some(Self { who: if is_many { Who::Many } else { Who::One }, is_he, begins })
    }
}

/// Now or then, for those of whom "they read" can be both.
fn time(look: &Look<'_>, reader: &Reader) -> Way {
    if look.near(20, &["yesterday", "ago", "somewhere", "earlier"]) || names_a_time_gone_by(look) {
        return RED;
    }
    match verb_nearest_to(look, reader) {
        Some(Time::Then) => return RED,
        Some(Time::Now) => return REED,
        None => {}
    }
    if look.near(12, HOW_OFTEN) || names_how_much(look) {
        return REED;
    }
    // In what is read aloud somebody mostly tells what they did, and of people in general it is
    // mostly said what they do.
    match reader.who {
        Who::Speaker | Who::They | Who::One => RED,
        Who::Many => REED,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Time {
    Now,
    Then,
}

/// The time of the other verb of the sentence, or of the nearer one where there are more.
fn verb_nearest_to(look: &Look<'_>, reader: &Reader) -> Option<Time> {
    let time_at = |place: isize| match look.kind_at(place) {
        // The same word again tells nothing, and "I have lived here since" neither.
        _ if matches!(look.at(place), "read" | "have" | "has") => None,
        "VBD" => Some(Time::Then),
        "VBP" | "VBZ" => Some(Time::Now),
        "MD" if matches!(look.at(place), "could" | "would" | "couldn't" | "wouldn't") => Some(Time::Then),
        "MD" => Some(Time::Now),
        _ => None,
    };
    let is_there = |place: &isize| !look.kind_at(*place).is_empty();
    // "I read that whales sleep standing up", "They read the reports that are written for them": what
    // is read has a time of its own.
    let mut is_about = look.after(&["about", "how", "that", "why"]) && look.kind_at(2) != ".";
    let after = (1..).take_while(is_there).find_map(|place| {
        let kind = look.kind_at(place);
        if matches!(kind, "WDT" | "WP") {
            is_about = true;
        } else if is_mark(kind) || kind == "CC" {
            is_about = false;
        }
        time_at(place).filter(|time| !is_about || *time == Time::Then).map(|time| (place, time))
    });
    // "This is the letter that I read to him": it is there now, and was read then.
    let is_aside =
        matches!(look.kind_at(reader.begins - 1), "WDT" | "WP") || look.at(reader.begins - 1) == "that";
    let before = (1..).map(|place| -place).take_while(is_there).find_map(|place| {
        time_at(place).filter(|time| !is_aside || *time == Time::Then).map(|time| (-place, time))
    });
    match (before, after) {
        (Some(before), Some(after)) => Some(if before.0 <= after.0 { before.1 } else { after.1 }),
        (found, None) | (None, found) => found.map(|(_, time)| time),
    }
}

/// "Last year", "the other day", "in my youth", "in 1963", "in the papers".
fn names_a_time_gone_by(look: &Look<'_>) -> bool {
    (-20..20).any(|place| {
        let (word, next) = (look.at(place), look.at(place + 1));
        match word {
            "last" | "that" | "other" => TIMES.contains(&next),
            // "I never read such rubbish in my life."
            "my" | "our" | "his" | "her" | "their" => {
                matches!(next, "life" | "lives" | "childhood" | "youth") && look.at(place - 1) == "in"
            }
            "in" | "since" | "of" | "until" | "during" => {
                let is_year = next.len() == 4 && (next.starts_with('1') || next.starts_with("20"));
                is_year && next.bytes().all(|byte| byte.is_ascii_digit())
            }
            "the" => matches!(next, "paper" | "papers" | "news") && look.at(place - 1) == "in",
            _ => false,
        }
    })
}

/// "Two books a week", "on Sundays".
fn names_how_much(look: &Look<'_>) -> bool {
    (-12..12).any(|place| match look.at(place) {
        "a" => matches!(look.at(place + 1), "minute" | "day" | "week" | "month" | "year" | "lot"),
        "on" => look.at(place + 1).ends_with("days"),
        "these" => look.at(place + 1) == "days",
        _ => false,
    })
}

const DO: &[&str] = &[
    "do",
    "does",
    "did",
    "don't",
    "doesn't",
    "didn't",
    "can't",
    "couldn't",
    "won't",
    "wouldn't",
    "shouldn't",
    "mustn't",
    "mightn't",
    "needn't",
];
/// What somebody does so that another reads, or while they read.
const LETS: &[&str] = &[
    "let", "lets", "letting", "make", "makes", "made", "making", "help", "helps", "helped", "helping",
    "hear", "hears", "heard", "hearing", "watch", "watches", "watched", "watching", "see", "saw", "seen",
];
const ARTICLES: &[&str] =
    &["a", "an", "the", "my", "your", "his", "its", "our", "their", "no", "this", "whose", "another"];
const MANY: &[&str] = &[
    "all", "both", "few", "many", "most", "others", "several", "some", "these", "those", "two", "three",
    "four", "five", "half",
];
/// Many, in a word for one.
const GROUPS: &[&str] = &[
    "couple",
    "dozens",
    "group",
    "handful",
    "hundreds",
    "lot",
    "majority",
    "millions",
    "number",
    "thousands",
];
const JOINED: &[&str] = &["at", "behind", "beside", "from", "in", "near", "on", "with"];
const HOW_OFTEN: &[&str] = &[
    "always",
    "daily",
    "each",
    "every",
    "generally",
    "mostly",
    "never",
    "normally",
    "now",
    "nowadays",
    "occasionally",
    "often",
    "rarely",
    "regularly",
    "seldom",
    "sometimes",
    "usually",
    "whenever",
];
const TIMES: &[&str] = &[
    "afternoon",
    "autumn",
    "day",
    "evening",
    "fall",
    "month",
    "morning",
    "night",
    "spring",
    "summer",
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "time",
    "week",
    "weekend",
    "winter",
    "year",
];
