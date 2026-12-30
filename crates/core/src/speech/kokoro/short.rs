//! What is written short and said in full: St. Louis, Louis XIV, Chapter IX, 5 km, Capt. Cook.
//!
//! The phonemizer writes out numbers, dates, prices, "Mr." and "Dr.". The rest it takes for words
//! nobody knows, and guesses: "St." came out as "stector", "Mt." as "etstiz", and Louis XIV was
//! "Louis ex-eye-vee". Here stand the ones that books and articles are full of and that can be
//! told by what is next to them. Anything else is said as it was.

use misaki_rs::MToken;

/// Has these said in full. `say` gives the sounds of a few words.
pub(super) fn write_out(tokens: &mut [MToken], say: impl Fn(&str) -> Option<String>) {
    let words: Vec<usize> = (0..tokens.len()).filter(|at| !tokens[*at].text.trim().is_empty()).collect();
    // The numeral before this one, for "Books II and III" and "Louis XV and XVI".
    let mut numeral: Option<(usize, Numeral)> = None;
    for (row, at) in words.iter().copied().enumerate() {
        let near = Near { tokens, words: &words, row };
        let full = if let Some((value, kind)) = near.numeral(numeral) {
            numeral = Some((row, kind));
            Some(match kind {
                Numeral::Count => value.to_string(),
                Numeral::Ruler => format!("the {}", ordinal(value)),
            })
        } else {
            near.short()
        };
        let Some((full, sounds)) = full.and_then(|full| say(&full).map(|sounds| (full, sounds))) else {
            continue;
        };
        let is_last = row + 1 == words.len();
        let dot = near.has_dot_of_its_own().then(|| words[row + 1]);
        let (text, has_dot) = (tokens[at].text.clone(), tokens[at].text.ends_with('.'));
        let sounds = match text.strip_suffix("'s").or_else(|| text.strip_suffix("\u{2019}s")) {
            Some(_) => format!("{sounds}z"),
            // The full stop of the sentence is in the word.
            None if is_last && has_dot => format!("{sounds}."),
            None if near.is_before_money() => format!("{sounds} "),
            None => sounds,
        };
        if let Some(before) = row.checked_sub(1) {
            super::two_ways::before(&mut tokens[words[before]], &sounds);
        }
        let ends = text.strip_suffix("'s").or_else(|| text.strip_suffix("\u{2019}s")).map_or("", |_| "'s");
        // For who is handed words and not sounds (`written_out`).
        tokens[at].underscore_mut().alias = Some(full + ends + if is_last && has_dot { "." } else { "" });
        tokens[at].phonemes = Some(sounds);
        // "Maj. Tom": no sentence ends there.
        if let Some(dot) = dot {
            tokens[dot].phonemes = None;
            tokens[dot].underscore_mut().alias = Some(String::new());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Numeral {
    /// Chapter IX: nine.
    Count,
    /// Louis XIV: the fourteenth.
    Ruler,
}

/// A word, and what stands around it.
struct Near<'a> {
    tokens: &'a [MToken],
    words: &'a [usize],
    row: usize,
}

impl Near<'_> {
    fn token(&self, place: isize) -> Option<&MToken> {
        Some(&self.tokens[*self.words.get(self.row.checked_add_signed(place)?)?])
    }

    fn at(&self, place: isize) -> &str {
        self.token(place).map_or("", |token| token.text.as_str())
    }

    fn is_name(&self, place: isize) -> bool {
        self.at(place).starts_with(char::is_uppercase)
    }

    fn is_number(&self, place: isize) -> bool {
        self.at(place).starts_with(|first: char| first.is_ascii_digit())
    }

    /// "US$5".
    fn is_before_money(&self) -> bool {
        self.at(1).starts_with('$')
    }

    /// Whether the full stop after it is a token by itself, and the sentence goes on.
    fn is_dotted_apart(&self) -> bool {
        self.at(1) == "." && self.token(0).is_some_and(|token| token.whitespace.is_empty())
    }

    /// The same, for a word that is written with one and does not end the sentence by it.
    fn has_dot_of_its_own(&self) -> bool {
        self.is_dotted_apart()
            && (find(TITLES, self.at(0)).is_some() || find(PLACES, self.at(0)).is_some())
            && !self.at(2).is_empty()
    }

    /// The words that are meant by a short one.
    fn short(&self) -> Option<String> {
        let text = self.at(0);
        let bare = text.trim_end_matches('.');
        let has_dot = bare.len() < text.len() || self.is_dotted_apart();
        let next = if self.is_dotted_apart() { 2 } else { 1 };
        // It is taken for the word "us" there.
        if text == "US" && self.is_before_money() {
            return Some("U.S.".to_string());
        }
        if bare == "St" {
            // "221 Baker St. London", "5th St. NW", and "5 St. Mary's Road".
            let is_ordinal = self.is_number(-1) && self.at(-1).ends_with(char::is_alphabetic);
            let is_address = is_ordinal || (self.is_name(-1) && self.is_number(-2));
            return if self.is_name(next) && !is_address {
                Some("Saint".to_string())
            } else {
                (has_dot || self.is_name(-1)).then(|| "Street".to_string())
            };
        }
        if let Some(full) = find(AFTER_NAMES, bare) {
            let follows = self.is_name(-1) || matches!(self.at(-1), "and" | "&" | ",");
            return (has_dot && follows).then(|| full.to_string());
        }
        if let Some(full) = find(TITLES, bare) {
            return (has_dot && self.is_name(next)).then(|| full.to_string());
        }
        if let Some(full) = find(MONTHS, bare) {
            return (has_dot && (self.is_number(next) || self.is_number(-1))).then(|| full.to_string());
        }
        if let Some(full) = find(PLACES, bare) {
            // "See Vol. 2" is two sentences to what divides a text, and the first ends there.
            let is_cut = self.at(next).is_empty() && bare.len() > 2;
            let leads = self.is_number(next) || roman(self.at(next)).is_some() || is_cut;
            return (has_dot && leads).then(|| full.to_string());
        }
        self.unit(bare)
    }

    /// "5 km", and "5km", which is one word to the phonemizer.
    fn unit(&self, bare: &str) -> Option<String> {
        let letters = bare.find(|letter: char| !letter.is_ascii_digit() && !matches!(letter, '.' | ','))?;
        let (number, short) = bare.split_at(letters);
        // "A 5-km run".
        let (short, is_joined) = short.strip_prefix('-').map_or((short, false), |short| (short, true));
        let (of, is_apart) = if number.is_empty() { (self.at(-1), true) } else { (number, false) };
        if !of.starts_with(|first: char| first.is_ascii_digit()) {
            return None;
        }
        // The number of a page, which old books on the web have in their text: "0023m", "20009m".
        let is_page = (of.len() > 1 && of.starts_with('0')) || (of.len() > 4 && !is_apart);
        if is_page && of.bytes().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        // "$5 m" is money.
        let amount = self.token(if is_apart { -1 } else { 0 })?;
        if amount.underscore.as_ref().is_some_and(|more| more.currency.is_some()) {
            return None;
        }
        let (_, one, many) = UNITS.iter().find(|(known, ..)| *known == short)?;
        let unit = if of == "1" || is_joined { one } else { many };
        Some(if is_apart { (*unit).to_string() } else { format!("{number} {unit}") })
    }

    /// The number that a Roman numeral stands for, where it is one: "I" is a word, "an IV" is a
    /// drip, and "XL" a size.
    fn numeral(&self, last: Option<(usize, Numeral)>) -> Option<(u32, Numeral)> {
        let text = self.at(0).trim_end_matches('.');
        let text = text.strip_suffix("'s").or_else(|| text.strip_suffix("\u{2019}s")).unwrap_or(text);
        let value = roman(text)?;
        let is_word = text == "I";
        let before = if self.at(-1) == "." { self.at(-2) } else { self.at(-1).trim_end_matches('.') };
        let small = before.to_lowercase();
        let is_heading = HEADINGS.contains(&small.trim_end_matches('s'));
        if is_heading && matches!(text, "C" | "L") {
            return None;
        }
        // "The chapter I read", and "Chapter I".
        if is_heading && (!is_word || self.is_heading_of_first(before)) {
            return Some((value, Numeral::Count));
        }
        if RULERS.contains(&before) && value < 40 && (!is_word || !self.has_verb_next()) {
            return Some((value, Numeral::Ruler));
        }
        // "Books II and III".
        if let Some((row, kind)) = last
            && !is_word
            && self.row - row == 2
            && matches!(before, "and" | "or" | "to" | "," | "&" | "-" | "\u{2013}")
        {
            return Some((value, kind));
        }
        // Rocky II, and a chapter that has no other name: "XIV. The Counterpane".
        let is_plain = text.len() > 1 && text.chars().all(|letter| matches!(letter, 'I' | 'V' | 'X'));
        // After a name "XXX" is kisses.
        let follows_name = self.is_name(-1)
            && self.token(-1).is_some_and(|token| token.tag.starts_with("NN"))
            && !matches!(text, "XX" | "XXX");
        (is_plain && (follows_name || self.row == 0)).then_some((value, Numeral::Count))
    }

    fn is_heading_of_first(&self, heading: &str) -> bool {
        let is_world_war = heading == "War" && self.at(-2) == "World";
        let is_all_capitals = heading.len() > 1 && !heading.contains(char::is_lowercase);
        is_world_war || is_all_capitals || (heading.starts_with(char::is_uppercase) && !self.has_verb_next())
    }

    /// Whether "I" is somebody who does something. What only somebody else can do, "is" and "has",
    /// is not counted.
    fn has_verb_next(&self) -> bool {
        self.token(1).is_some_and(|token| matches!(token.tag.as_str(), "VBP" | "VBD" | "MD" | "RB"))
    }
}

/// The value of a numeral that is written as it should be: IX and not VIIII.
fn roman(text: &str) -> Option<u32> {
    const STEPS: &[(&str, u32)] =
        &[("C", 100), ("XC", 90), ("L", 50), ("XL", 40), ("X", 10), ("IX", 9), ("V", 5), ("IV", 4), ("I", 1)];
    let (mut rest, mut value) = (text, 0);
    for (letters, worth) in STEPS {
        let mut times = 0;
        while let Some(left) = rest.strip_prefix(letters) {
            (rest, value, times) = (left, value + worth, times + 1);
            let most = if matches!(*letters, "C" | "X" | "I") { 3 } else { 1 };
            if times == most {
                break;
            }
        }
    }
    (rest.is_empty() && value > 0).then_some(value)
}

fn ordinal(value: u32) -> String {
    let end = match (value % 10, value % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{value}{end}")
}

fn find(list: &[(&str, &'static str)], short: &str) -> Option<&'static str> {
    list.iter().find(|(known, _)| *known == short).map(|(_, full)| *full)
}

/// Before a name.
const TITLES: &[(&str, &str)] = &[
    ("Capt", "Captain"),
    ("Col", "Colonel"),
    ("Cpl", "Corporal"),
    ("Fr", "Father"),
    ("Ft", "Fort"),
    ("Gen", "General"),
    ("Gov", "Governor"),
    ("Hon", "Honorable"),
    ("Lt", "Lieutenant"),
    ("Maj", "Major"),
    ("Mlle", "Mademoiselle"),
    ("Mme", "Madame"),
    ("Mt", "Mount"),
    ("Rep", "Representative"),
    ("Rev", "Reverend"),
    ("Sen", "Senator"),
    ("Sgt", "Sergeant"),
];

/// After one.
const AFTER_NAMES: &[(&str, &str)] = &[
    ("Bros", "Brothers"),
    ("Co", "Company"),
    ("Corp", "Corporation"),
    ("Inc", "Incorporated"),
    ("Jr", "Junior"),
    ("Ltd", "Limited"),
    ("Sr", "Senior"),
];

/// With a day or a year.
const MONTHS: &[(&str, &str)] = &[
    ("Jan", "January"),
    ("Feb", "February"),
    ("Mar", "March"),
    ("Apr", "April"),
    ("Jun", "June"),
    ("Jul", "July"),
    ("Aug", "August"),
    ("Sep", "September"),
    ("Sept", "September"),
    ("Oct", "October"),
    ("Nov", "November"),
    ("Dec", "December"),
];

/// Before a number.
const PLACES: &[(&str, &str)] = &[
    ("c", "circa"),
    ("ca", "circa"),
    ("Ch", "chapter"),
    ("ch", "chapter"),
    ("Fig", "figure"),
    ("fig", "figure"),
    ("Figs", "figures"),
    ("figs", "figures"),
    ("p", "page"),
    ("pp", "pages"),
    ("Vol", "volume"),
    ("vol", "volume"),
    ("Vols", "volumes"),
    ("vols", "volumes"),
];

/// After a number: one of them, and more.
const UNITS: &[(&str, &str, &str)] = &[
    ("mm", "millimeter", "millimeters"),
    ("cm", "centimeter", "centimeters"),
    ("m", "meter", "meters"),
    ("km", "kilometer", "kilometers"),
    ("km2", "square kilometer", "square kilometers"),
    ("km\u{b2}", "square kilometer", "square kilometers"),
    ("m2", "square meter", "square meters"),
    ("m\u{b2}", "square meter", "square meters"),
    ("km/h", "kilometer per hour", "kilometers per hour"),
    ("mph", "mile per hour", "miles per hour"),
    ("ft", "foot", "feet"),
    ("mi", "mile", "miles"),
    ("mg", "milligram", "milligrams"),
    ("g", "gram", "grams"),
    ("kg", "kilogram", "kilograms"),
    ("lb", "pound", "pounds"),
    ("lbs", "pound", "pounds"),
    ("oz", "ounce", "ounces"),
    ("ml", "milliliter", "milliliters"),
    ("min", "minute", "minutes"),
    ("hr", "hour", "hours"),
    ("hrs", "hour", "hours"),
    ("Hz", "hertz", "hertz"),
    ("kHz", "kilohertz", "kilohertz"),
    ("MHz", "megahertz", "megahertz"),
    ("GHz", "gigahertz", "gigahertz"),
    ("\u{b0}C", "degree Celsius", "degrees Celsius"),
    ("\u{b0}F", "degree Fahrenheit", "degrees Fahrenheit"),
];

/// What is counted with Roman numerals.
const HEADINGS: &[&str] = &[
    "act", "appendix", "article", "book", "bowl", "canto", "chapter", "class", "corp", "figure", "grade",
    "group", "lesson", "level", "part", "phase", "plate", "scene", "section", "sonnet", "stage", "stave",
    "symphony", "table", "title", "type", "vol", "volume", "war",
];

/// Whom there was more than one of. A name that is not here is counted as a film is: Rocky two.
const RULERS: &[&str] = &[
    "Albert",
    "Alexander",
    "Alfonso",
    "Amadeus",
    "Amenhotep",
    "Antiochus",
    "Benedict",
    "Boniface",
    "Carlos",
    "Catherine",
    "Charles",
    "Christian",
    "Clement",
    "Constantine",
    "Darius",
    "David",
    "Edward",
    "Elizabeth",
    "Emmanuel",
    "Ferdinand",
    "Francis",
    "Franz",
    "Frederick",
    "Friedrich",
    "George",
    "Gregory",
    "Gustav",
    "Haakon",
    "Harald",
    "Henri",
    "Henry",
    "Innocent",
    "Isabella",
    "Ivan",
    "James",
    "John",
    "Julius",
    "Leo",
    "Leopold",
    "Louis",
    "Manuel",
    "Mary",
    "Mehmed",
    "Murad",
    "Napoleon",
    "Nicholas",
    "Otto",
    "Paul",
    "Pedro",
    "Peter",
    "Philip",
    "Pius",
    "Ptolemy",
    "Ramesses",
    "Rameses",
    "Richard",
    "Robert",
    "Rudolf",
    "Sixtus",
    "Stephen",
    "Thutmose",
    "Umberto",
    "Urban",
    "Victor-Emmanuel",
    "Wilhelm",
    "William",
    "Xerxes",
];

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::speech::Accent;
    use crate::speech::kokoro::Fallbacks;
    use crate::speech::kokoro::phonemes::Phonemizer;

    /// What is written, and the same in full. Both have to sound alike.
    pub(in crate::speech::kokoro) const PAIRS: &[(&str, &str)] = &[
        ("We went to St. Louis and St. Mary's.", "We went to Saint Louis and Saint Mary's."),
        ("Mrs. St. Clair met St Andrew.", "Mrs. Saint Clair met Saint Andrew."),
        ("He left Baker St. at noon.", "He left Baker Street at noon."),
        ("They live on Baker St.", "They live on Baker Street."),
        ("He is at 221 Baker St. London.", "He is at 221 Baker Street London."),
        ("We met on 5th St. NW.", "We met on 5th Street NW."),
        ("We live at 5 St. Mary's Road.", "We live at 5 Saint Mary's Road."),
        (
            "Louis XIV built it, and Henry VIII did not.",
            "Louis the 14th built it, and Henry the 8th did not.",
        ),
        ("Louis XV and XVI came.", "Louis the 15th and the 16th came."),
        ("Chapter IX is long.", "Chapter 9 is long."),
        ("CHAPTER XLIV", "CHAPTER 44"),
        ("Chapter I", "Chapter 1"),
        ("World War I was long, and World War II too.", "World War 1 was long, and World War 2 too."),
        ("Books II and III are lost.", "Books 2 and 3 are lost."),
        ("See Act V, Scene II.", "See Act 5, Scene 2."),
        ("A grade II building.", "A grade 2 building."),
        ("He saw Rocky II again.", "He saw Rocky 2 again."),
        ("Capt. Kidd met Lt. Dan.", "Captain Kidd met Lieutenant Dan."),
        ("Maj. Tom and Sgt. Pepper sang.", "Major Tom and Sergeant Pepper sang."),
        ("The top of Mt. Eryx is bare.", "The top of Mount Eryx is bare."),
        ("John Conyers Jr. spoke.", "John Conyers Junior spoke."),
        ("Sears and Co. paid.", "Sears and Company paid."),
        ("On Jan. 5 it rained.", "On January 5 it rained."),
        ("It ended on 12 Dec. 1999.", "It ended on 12 December 1999."),
        ("See vol. 2 and p. 5 and fig. 6.", "See volume 2 and page 5 and figure 6."),
        ("It is 5 km long and 1 m wide.", "It is 5 kilometers long and 1 meter wide."),
        ("It is 5km away.", "It is 5 kilometers away."),
        ("A 5-km run.", "A 5 kilometer run."),
        ("It cost US$5 million.", "It cost U.S. 5 million dollars."),
        ("Look into Vol.", "Look into volume."),
        ("It weighs 70 kg, or 154 lbs.", "It weighs 70 kilograms, or 154 pounds."),
        ("It ran 60 mph and then 90 km/h.", "It ran 60 miles per hour and then 90 kilometers per hour."),
        (
            "It is 10 °C here and 50°F there.",
            "It is 10 degrees Celsius here and 50 degrees Fahrenheit there.",
        ),
    ];

    /// What looks like one of them and is not: said as it was before.
    const LEFT: &[&str] = &[
        "The chapter I read was long.",
        "In the part I played I sang.",
        "With Henry I was happy.",
        "Chapter I wrote was long.",
        "The nurse put in an IV.",
        "He takes an XL.",
        "Love from Anna XXX",
        "I met Jan. She sang.",
        "He raised $5 m in a year.",
        "It ends here. 0023m Another page. 20009m And another.",
        "Vitamin C and Malcolm X.",
        "She had a Co in her hand.",
    ];

    fn phonemizer() -> Phonemizer {
        let fallbacks = Fallbacks::guessing().expect("the weights are in the crate");
        Phonemizer::new(fallbacks.american, fallbacks.british).expect("a phonemizer")
    }

    fn say(phonemizer: &Phonemizer, text: &str, accent: Accent) -> String {
        let spoken = phonemizer.phonemize(text, accent, &[]).expect("sounds");
        phonemizer.written(&spoken.tokens)
    }

    #[test]
    fn what_is_written_short_is_said_in_full() {
        let phonemizer = phonemizer();
        let mut wrong = Vec::new();
        for (short, full) in PAIRS {
            for accent in [Accent::American, Accent::British] {
                let (is, wanted) = (say(&phonemizer, short, accent), say(&phonemizer, full, accent));
                // How loud a word is depends on what the phonemizer took it for.
                let plain = |sounds: &str| sounds.replace(['ˈ', 'ˌ'], "");
                if plain(&is) != plain(&wanted) {
                    wrong.push(format!("{short}\n  is     {is}\n  wanted {wanted}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn what_only_looks_like_it_is_left_alone() {
        let phonemizer = phonemizer();
        for text in LEFT {
            let as_it_was = phonemizer.by_the_dictionary(text, Accent::American).expect("tokens");
            let mut now = as_it_was.clone();
            write_out(&mut now, |words| Some(words.to_string()));
            let sounds = |tokens: &[MToken]| -> Vec<Option<String>> {
                tokens.iter().map(|token| token.phonemes.clone()).collect()
            };
            assert_eq!(sounds(&now), sounds(&as_it_was), "{text}");
        }
    }

    #[test]
    fn a_word_that_is_said_in_full_keeps_its_place() {
        let text = "Capt. Kidd left St. Louis for 5 km, and Sgt. Pepper read Chapter IX.";
        let spoken = phonemizer().phonemize(text, Accent::American, &[]).expect("sounds");
        let words: Vec<&str> = spoken.words.iter().map(|word| &text[word.text.clone()]).collect();
        let written = ["Capt.", "Kidd", "left", "St.", "Louis", "for", "5", "km", "and", "Sgt", "Pepper"];
        assert_eq!(words, [&written[..], &["read", "Chapter", "IX"]].concat());
    }

    #[test]
    fn roman_numerals_are_read_as_they_should_be_written() {
        let read: Vec<Option<u32>> =
            ["IV", "XIV", "XXXIX", "XLIV", "CXXXVI", "IIII", "VX", "", "HI"].map(roman).into();
        let wanted = [Some(4), Some(14), Some(39), Some(44), Some(136), None, None, None, None];
        assert_eq!(read, wanted);
    }
}
