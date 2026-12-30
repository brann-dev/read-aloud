//! All the other words that are said two ways, each with a rule of its own. Where nothing around
//! the word decides, the first of its two ways stands, or what the dictionary has for its kind.

use super::Way;
use super::seen::{BE, GET, HAVE, Look, is_article, is_noun};

const YOOST: Way = ("jˈust", "jˈuːst");
const YOOZD: Way = ("jˈuzd", "jˈuːzd");

/// "She used a knife", "it was used to cut stone"; "he used to live here", "she is used to it".
pub(super) fn used(look: &Look<'_>) -> Option<Way> {
    if look.at(1) != "to" {
        return Some(YOOZD);
    }
    let place = look.back_over(|look, place| look.kind_at(place).starts_with("RB"));
    let before = look.at(place);
    let has_grown = GET.contains(&before)
        || matches!(before, "become" | "became" | "becoming" | "grow" | "grew" | "grown" | "did" | "didn't");
    if look.kind() == "VBD" || has_grown || look.at(2) == "be" {
        return Some(YOOST);
    }
    // "Used to great effect" is neither of the two after "used to".
    if look.after_within(5, &["effect", "extent", "advantage"]) {
        return Some(YOOZD);
    }
    if look.kind_at(2) != "VB" {
        return Some(YOOST);
    }
    // "He was not used to wait" is an older way to say it, of somebody and not of a thing.
    let whose = look.at(look.back_from(place + 1, |look, place| {
        BE.contains(&look.at(place))
            || HAVE.contains(&look.at(place))
            || look.kind_at(place).starts_with("RB")
    }));
    let is_somebody = BE.contains(&before) && matches!(whose, "i" | "he" | "she" | "we" | "you" | "who");
    // "My old father used to say": the phonemizer sees something that was used.
    let is_their_verb = is_noun(look.kind_at(-1)) && !look.has_another_verb() && !look.has_before("VBG");
    Some(if is_somebody || is_their_verb { YOOST } else { YOOZD })
}

const LEED: Way = ("lˈid", "lˈiːd");
const LED: Way = ("lˈɛd", "lˈɛd");

/// The first place, and the metal. The metal is a stuff, like water: "made of lead", "lead is
/// heavy". Of the other there is always one: "the lead", "a lead of three points".
pub(super) fn lead(look: &Look<'_>) -> Option<Way> {
    let is_verb = look.kind().starts_with('V')
        || (look.is_first() && matches!(look.kind_at(1), "IN" | "RP" | "DT" | "PRP" | "PRP$"));
    if is_verb {
        return Some(LEED);
    }
    if look.near(4, BESIDE_LEAD) || look.after(OF_LEAD) {
        return Some(LED);
    }
    if is_noun(look.kind_at(1)) {
        let next = look.at(1).trim_end_matches('s');
        // "The lead singer", "a lead investigator": most who do something end so.
        let is_somebody =
            ["er", "or", "ist", "ian", "tant", "dent", "man"].iter().any(|end| next.ends_with(end));
        return Some(if is_somebody || FIRST_OF_ITS_KIND.contains(&next) { LEED } else { LED });
    }
    // "The family lead", "his leader's lead"; and "some lead", which is of the metal.
    let place = look.back_over(|look, place| {
        let is_owner = look.at(place).ends_with("'s");
        look.kind_at(place).starts_with("JJ") || (is_noun(look.kind_at(place)) && !is_owner)
    });
    let is_one = look.at(place).ends_with("'s")
        || (is_article(look.kind_at(place)) && !matches!(look.at(place), "some" | "any"))
        || matches!(look.kind_at(place), "CD" | "PRP");
    let is_sounding = look.before(&["the"]) && look.before_within(3, &["cast", "heave", "heaved", "swing"]);
    let is_metal =
        look.before(&["enough", "less", "melted", "molten", "more", "much"]) || !is_one || is_sounding;
    Some(if is_metal { LED } else { LEED })
}

const OF_LEAD: &[&str] =
    &["balloon", "crystal", "foil", "lined", "paint", "paper", "water", "weight", "weights"];
const BESIDE_LEAD: &[&str] = &[
    "aluminium",
    "aluminum",
    "arsenic",
    "asbestos",
    "blood",
    "cadmium",
    "coffin",
    "copper",
    "gasoline",
    "iron",
    "mercury",
    "metal",
    "metals",
    "mine",
    "mined",
    "nickel",
    "paint",
    "petrol",
    "pipe",
    "pipes",
    "poisoned",
    "poisoning",
    "roof",
    "silver",
    "smelter",
    "solder",
    "thieves",
    "tin",
    "toxic",
    "zinc",
];
const FIRST_OF_ITS_KIND: &[&str] = &[
    "actres",
    "article",
    "balance",
    "bank",
    "car",
    "change",
    "character",
    "climb",
    "counsel",
    "dog",
    "foot",
    "generation",
    "group",
    "guitar",
    "hand",
    "hook",
    "horse",
    "instrument",
    "jab",
    "leg",
    "part",
    "plane",
    "punch",
    "role",
    "sentence",
    "ship",
    "single",
    "sled",
    "story",
    "team",
    "time",
    "track",
    "trumpet",
    "uppercut",
    "vehicle",
    "violin",
    "vocal",
];

const BOH: Way = ("bˈO", "bˈQ");
const BOUGH: Way = ("bˈW", "bˈW");
const BOHZ: Way = ("bˈOz", "bˈQz");
const BOUGHZ: Way = ("bˈWz", "bˈWz");

/// The one with arrows, the one for a violin and the one in the hair; and what is made before a
/// king or on a stage, and the front of a ship.
pub(super) fn bow(look: &Look<'_>) -> Option<Way> {
    Some(if look.kind().starts_with('V') || is_bend_or_ship(look) { BOUGH } else { BOH })
}

pub(super) fn bows(look: &Look<'_>) -> Option<Way> {
    Some(if look.kind().starts_with('V') || is_bend_or_ship(look) { BOUGHZ } else { BOHZ })
}

fn is_bend_or_ship(look: &Look<'_>) -> bool {
    const WITH_ARROWS_OR_RIBBONS: &[&str] = &[
        "archer",
        "archers",
        "arrow",
        "arrows",
        "cello",
        "curls",
        "fiddle",
        "hair",
        "hunter",
        "hunters",
        "quiver",
        "ribbon",
        "ribbons",
        "shoot",
        "shot",
        "silk",
        "string",
        "stringing",
        "strings",
        "strung",
        "tie",
        "tied",
        "ties",
        "viola",
        "violin",
        "violinist",
        "wrapped",
    ];
    const SHIP: &[&str] = &[
        "aft",
        "anchor",
        "boat",
        "boats",
        "boat's",
        "deck",
        "harbour",
        "harbor",
        "port",
        "sail",
        "sails",
        "sea",
        "ship",
        "ships",
        "ship's",
        "spray",
        "starboard",
        "stern",
        "water",
        "wave",
        "waves",
    ];
    if look.near(9, WITH_ARROWS_OR_RIBBONS) {
        return false;
    }
    // "In the bows", "over the bow", "the weather bow".
    let is_place =
        |words: &[&str]| look.before(&["the", "her", "its", "our", "both"]) && words.contains(&look.at(-2));
    let is_front = look.near(9, SHIP)
        || look.after(&["door", "doors", "seat", "side", "thruster", "wave", "waves"])
        || look.before(&["lee", "weather", "larboard", "port"])
        || is_place(&["at", "in", "over", "off", "from"])
        || (look.word() == "bows"
            && is_place(&["against", "before", "beneath", "on", "to", "towards", "under", "upon"]));
    if is_front {
        return true;
    }
    const BENDING: &[&str] = &[
        "courteous",
        "courtly",
        "curt",
        "deep",
        "elaborate",
        "final",
        "formal",
        "graceful",
        "grave",
        "last",
        "low",
        "mocking",
        "parting",
        "polite",
        "profound",
        "respectful",
        "slight",
        "solemn",
        "stiff",
        "sweeping",
    ];
    const MAKES: &[&str] = &[
        "answered", "gave", "give", "gives", "made", "make", "makes", "making", "return", "returned", "take",
        "taken", "takes", "taking", "took", "with",
    ];
    look.before(BENDING)
        || (look.before(&["a", "his", "their", "her", "my"])
            && look.at(-2) != "for"
            && MAKES.contains(&look.at(-2)))
        || (look.before(&["little", "small"]) && look.before_within(4, &["gave", "made", "with"]))
        || (look.before(&["many"]) && look.word() == "bows")
        || (look.before(&["more"]) && look.at(-2) == "one")
        || look.near(3, &["curtsey", "curtsy", "curtseys", "curtsies", "scrape", "smiles"])
}

/// Of a voice, a guitar and a loudspeaker, and the fish.
pub(super) fn bass(look: &Look<'_>) -> Option<Way> {
    const FISH: &[&str] = &[
        "angler",
        "anglers",
        "bait",
        "boat",
        "catch",
        "caught",
        "cod",
        "fillet",
        "fillets",
        "fish",
        "fished",
        "fishing",
        "fry",
        "fried",
        "grilled",
        "lake",
        "largemouth",
        "perch",
        "pike",
        "pond",
        "river",
        "salmon",
        "sea",
        "smallmouth",
        "striped",
        "trout",
    ];
    let is_fish = look.near(9, FISH);
    Some(match (look.word(), is_fish) {
        ("bass", false) => ("bˈAs", "bˈAs"),
        ("bass", true) => ("bˈæs", "bˈas"),
        (_, false) => ("bˈAsᵻz", "bˈAsɪz"),
        (_, true) => ("bˈæsᵻz", "bˈasɪz"),
    })
}

/// What is wept, and what is torn. A verb is always the second.
pub(super) fn tear(look: &Look<'_>) -> Option<Way> {
    const TORN: &[&str] = &[
        "artery",
        "canvas",
        "cartilage",
        "cloth",
        "coat",
        "curtain",
        "curtains",
        "dress",
        "fabric",
        "jacket",
        "jeans",
        "knee",
        "ligament",
        "lining",
        "muscle",
        "net",
        "page",
        "paper",
        "retina",
        "sail",
        "sails",
        "seam",
        "shirt",
        "skirt",
        "sleeve",
        "tendon",
        "tent",
        "tissue",
        "trousers",
        "wall",
    ];
    let is_verb = look.kind().starts_with('V')
        || (look.is_first() && look.after(&["along", "off", "out", "up", "open", "the", "it", "here"]));
    let is_torn = (look.before(&["and"]) && look.at(-2) == "wear")
        || (!look.near(6, &["eye", "eyes", "cheek", "cheeks", "face"]) && look.near(6, TORN));
    Some(match (look.word(), is_verb || is_torn) {
        ("tear", false) => ("tˈɪɹ", "tˈɪə"),
        ("tear", true) => ("tˈɛɹ", "tˈɛː"),
        (_, false) => ("tˈɪɹz", "tˈɪəz"),
        (_, true) => ("tˈɛɹz", "tˈɛːz"),
    })
}

/// "The path wound away", "it was wound about her head", "a wound string"; and what a knife makes.
pub(super) fn wound(look: &Look<'_>) -> Option<Way> {
    const GOES: &[&str] = &[
        "about", "across", "along", "around", "away", "back", "down", "its", "off", "onto", "round",
        "through", "tightly", "up", "upon",
    ];
    const OF_WIRE: &[&str] = &["coil", "coils", "core", "string", "strings", "wire"];
    let before = look.at(look.back_over(|look, place| look.kind_at(place).starts_with("RB")));
    let is_wind = look.after(GOES)
        && !matches!(look.kind_at(-1), "TO" | "MD" | "JJ" | "NN")
        && !is_article(look.kind_at(-1));
    let is_wound = is_wind || BE.contains(&before) || look.after(OF_WIRE);
    is_wound.then_some(("wˈWnd", "wˈWnd"))
}

/// "The path winds down to the sea": the phonemizer takes it for a noun after another one.
pub(super) fn wind(look: &Look<'_>) -> Option<Way> {
    const GOES: &[&str] = &[
        "across", "along", "around", "back", "between", "down", "into", "its", "past", "round", "their",
        "through", "up",
    ];
    const WAYS: &[&str] = &[
        "alley",
        "canyon",
        "highway",
        "lane",
        "path",
        "queue",
        "river",
        "road",
        "stairs",
        "staircase",
        "steps",
        "stream",
        "street",
        "track",
        "trail",
        "tunnel",
        "valley",
        "wall",
        "way",
    ];
    let is_path = is_noun(look.kind())
        && is_noun(look.kind_at(-1))
        && look.after(GOES)
        && (look.before(WAYS) || !look.has_another_verb());
    is_path.then_some(match look.word() {
        "wind" => ("wˈInd", "wˈInd"),
        _ => ("wˈIndz", "wˈIndz"),
    })
}

/// "The shops close at six", "she heard the gate close behind him".
pub(super) fn close(look: &Look<'_>) -> Option<Way> {
    let is_verb = !look.kind().starts_with('V')
        && (matches!(look.kind_at(-1), "NNS" | "NNPS") || look.before(&["they", "we", "you"]))
        && (look.ends()
            || look.after(&["at", "early", "for", "in", "on", "their", "its", "the", "tomorrow"]))
        && look.at(2) != "hand"
        && !look.has_another_verb();
    let is_heard = !look.kind().starts_with('V')
        && look.before_within(4, &["feel", "felt", "hear", "heard", "let", "saw", "watched"])
        && is_noun(look.kind_at(-1))
        && look.after(&["again", "behind", "on", "with"]);
    let is_verb = is_verb || is_heard;
    is_verb.then_some(("klˈOz", "klˈQz"))
}

/// "He was told to live", which the phonemizer now and then takes for "to be heard live"; and "they
/// recorded the song live at the club", which it takes for where a song lives.
pub(super) fn live(look: &Look<'_>) -> Option<Way> {
    const PLAYED: &[&str] = &[
        "broadcast",
        "perform",
        "performed",
        "performing",
        "play",
        "played",
        "playing",
        "record",
        "recorded",
        "recording",
        "sang",
        "shown",
        "streamed",
    ];
    if look.kind().starts_with('V') {
        let is_played = matches!(look.kind_at(-1), "NN" | "NNP") && look.before_within(6, PLAYED);
        return is_played.then_some(("lˈIv", "lˈIv"));
    }
    let is_verb =
        matches!(look.kind_at(-1), "TO" | "MD") || look.before(&["did", "didn't", "do", "don't", "not"]);
    (is_verb && !is_noun(look.kind_at(1))).then_some(("lˈɪv", "lˈɪv"))
}

/// Of seats and of houses; and a quarrel, which is more often heard in Britain. Rowing is the first.
pub(super) fn row(look: &Look<'_>) -> Option<Way> {
    const AFLOAT: &[&str] =
        &["boat", "boats", "lake", "oar", "oars", "river", "sail", "sculls", "seat", "seats"];
    let is_line = look.before(&["in"]) || (look.before(&["a"]) && look.at(-2) == "in");
    if !is_noun(look.kind())
        || is_line
        || look.after(&["of", "after", "upon", "by", "houses"])
        || look.near(9, AFLOAT)
    {
        return None;
    }
    const LOUD: &[&str] = &[
        "almighty",
        "blazing",
        "diplomatic",
        "family",
        "fierce",
        "flaming",
        "furious",
        "heated",
        "political",
        "public",
        "terrible",
        "unholy",
    ];
    const MAKES: &[&str] = &[
        "cause", "causing", "had", "has", "have", "having", "kick", "kicked", "kicking", "made", "make",
        "making", "started", "want",
    ];
    let with_somebody = look.after(&["with"]) && matches!(look.kind_at(2), "DT" | "PRP" | "PRP$" | "NNP");
    let is_quarrel = look.before(LOUD)
        || with_somebody
        || look.after(&["about", "over", "between", "broke", "erupted"])
        || (look.before(&["a", "the"]) && look.before_within(4, MAKES))
        || (look.before(&["the"]) && look.before_within(3, &["what's"]))
        || (look.before(&["a"]) && look.is_quoted() && look.ends() && look.kind_at(-2).is_empty());
    is_quarrel.then_some(if look.word() == "row" { ("ɹˈW", "ɹˈW") } else { ("ɹˈWz", "ɹˈWz") })
}

/// "Minute traces" and "the differences are minute", where the phonemizer sees a noun.
pub(super) fn minute(look: &Look<'_>) -> Option<Way> {
    const SMALL: &[&str] = &[
        "amount",
        "amounts",
        "attention",
        "change",
        "changes",
        "crack",
        "cracks",
        "creatures",
        "detail",
        "details",
        "difference",
        "differences",
        "dose",
        "doses",
        "examination",
        "fraction",
        "fractions",
        "fragment",
        "fragments",
        "hairs",
        "holes",
        "inspection",
        "organisms",
        "particle",
        "particles",
        "quantities",
        "quantity",
        "scrutiny",
        "speck",
        "specks",
        "traces",
        "variations",
    ];
    let is_small = (look.after(SMALL) && look.kind_at(-1) != "CD") || BE.contains(&look.at(-1));
    is_small.then_some(("mInˈut", "mInjˈuːt"))
}

/// "Tired but content", and "to your heart's content".
pub(super) fn content(look: &Look<'_>) -> Option<Way> {
    const SEEMS: &[&str] =
        &["feel", "feels", "felt", "look", "looked", "rest", "seem", "seemed", "seems", "stay"];
    let after_a_quality = look.kind_at(-1) == "CC" && matches!(look.kind_at(-2), "JJ" | "VBN" | "VBD" | "RB");
    let before = look.at(look.back_over(|look, place| look.kind_at(place).starts_with("RB")));
    let is_happy = BE.contains(&before)
        || SEEMS.contains(&before)
        || after_a_quality
        || look.before(&["heart's", "hearts'"])
        || (look.after(&["to", "with"]) && !is_article(look.kind_at(-1)) && !is_noun(look.kind_at(-1)));
    is_happy.then_some(("kəntˈɛnt", "kəntˈɛnt"))
}

/// Whether it is what the noun before it does, although the phonemizer takes both for nouns:
/// "Metals contract as they cool". The sentence would have no verb without it.
fn is_the_verb(look: &Look<'_>) -> bool {
    is_noun(look.kind())
        && matches!(look.kind_at(-1), "NNS" | "NNPS")
        && !look.before_within(4, &["a", "an"])
        && !look.has_another_verb()
}

pub(super) fn contract(look: &Look<'_>) -> Option<Way> {
    is_the_verb(look).then_some(("kəntɹˈækt", "kəntɹˈakt"))
}

/// "Some soldiers desert in every war."
pub(super) fn desert(look: &Look<'_>) -> Option<Way> {
    is_the_verb(look).then_some(("dəzˈɜɹt", "dɪzˈɜːt"))
}

/// "Two thousand miles separate the brothers."
pub(super) fn separate(look: &Look<'_>) -> Option<Way> {
    let is_verb = matches!(look.kind_at(-1), "NNS" | "NNPS" | "PRP")
        && (is_article(look.kind_at(1)) || look.kind_at(1) == "PRP")
        && !look.has_another_verb();
    is_verb.then_some(("sˈɛpəɹˌAt", "sˈɛpəɹAt"))
}

/// "He got his just deserts."
pub(super) fn deserts(look: &Look<'_>) -> Option<Way> {
    look.before(&["just"]).then_some(("dəzˈɜɹts", "dɪzˈɜːts"))
}

/// "In the same deliberate, silvery tone."
pub(super) fn deliberate(look: &Look<'_>) -> Option<Way> {
    is_noun(look.kind()).then_some(("dəlˈɪbəɹət", "dɪlˈɪbəɹət"))
}

/// "Graduate school."
pub(super) fn graduate(look: &Look<'_>) -> Option<Way> {
    const STUDY: &[&str] = &[
        "course",
        "courses",
        "degree",
        "degrees",
        "program",
        "programme",
        "programs",
        "school",
        "schools",
        "student",
        "students",
        "studies",
        "study",
        "work",
    ];
    look.after(STUDY).then_some(("ɡɹˈæʤəwət", "ɡɹˈaʤʊət"))
}

/// "His invalid mother", and "the invalid looked up".
pub(super) fn invalid(look: &Look<'_>) -> Option<Way> {
    let next = look.kind_at(1);
    let is_noun = is_article(look.kind_at(-1)) && !next.starts_with("JJ") && !is_noun(next) && next != "CC";
    (is_noun || look.after(PERSONS)).then_some(("ˈɪnvəlɪd", "ˈɪnvəlɪd"))
}

const PERSONS: &[&str] = &[
    "aunt",
    "brother",
    "couple",
    "daughter",
    "father",
    "gentleman",
    "grandfather",
    "grandmother",
    "husband",
    "king",
    "ladies",
    "lady",
    "man",
    "men",
    "mother",
    "parent",
    "parents",
    "people",
    "person",
    "priest",
    "queen",
    "relative",
    "relatives",
    "servant",
    "sister",
    "son",
    "uncle",
    "widow",
    "wife",
    "woman",
    "women",
];

/// More than one base, and, where it is about reasons, more than one basis.
pub(super) fn bases(look: &Look<'_>) -> Option<Way> {
    const OF_THOUGHT: &[&str] = &[
        "biological",
        "conceptual",
        "empirical",
        "ethical",
        "factual",
        "genetic",
        "historical",
        "ideological",
        "intellectual",
        "legal",
        "logical",
        "molecular",
        "moral",
        "neural",
        "philosophical",
        "psychological",
        "scientific",
        "theoretical",
    ];
    const RESTS_ON: &[&str] = &[
        "argument",
        "arguments",
        "belief",
        "beliefs",
        "claim",
        "claims",
        "comparison",
        "conclusion",
        "conclusions",
        "decision",
        "decisions",
        "judgement",
        "judgment",
        "knowledge",
        "morality",
        "ruling",
        "theory",
        "thought",
    ];
    let is_basis = look.before(OF_THOUGHT) || (look.after(&["of", "for"]) && look.after_within(4, RESTS_ON));
    Some(if is_basis { ("bˈAsiz", "bˈAsiːz") } else { ("bˈAsᵻz", "bˈAsɪz") })
}

/// More than one axe, and, where something is measured or turns, more than one axis.
pub(super) fn axes(look: &Look<'_>) -> Option<Way> {
    const MEASURED: &[&str] = &[
        "chart",
        "circle",
        "circles",
        "coordinate",
        "coordinates",
        "diagram",
        "dimensions",
        "ellipse",
        "graph",
        "graphs",
        "horizontal",
        "intersect",
        "label",
        "labelled",
        "major",
        "minor",
        "parallel",
        "perpendicular",
        "plot",
        "principal",
        "rotate",
        "rotation",
        "scale",
        "symmetry",
        "time",
        "vertical",
        "x",
        "y",
        "z",
    ];
    Some(if look.near(12, MEASURED) { ("ˈæksˌiz", "ˈaksiːz") } else { ("ˈæksᵻz", "ˈaksɪz") })
}

/// "Send your resume."
pub(super) fn resume(look: &Look<'_>) -> Option<Way> {
    let is_thing = is_noun(look.kind()) || is_article(look.kind_at(-1));
    is_thing.then_some(match look.word() {
        "resume" => ("ɹˈɛzəmˌA", "ɹˈɛzjuːmA"),
        _ => ("ɹˈɛzəmˌAz", "ɹˈɛzjuːmAz"),
    })
}

/// "Polish your shoes", where the capital is only that of the sentence.
pub(super) fn polish(look: &Look<'_>) -> Option<Way> {
    let is_done = look.is_first() && (is_article(look.kind_at(1)) || look.kind_at(1) == "PRP");
    is_done.then_some(("pˈɑlɪʃ", "pˈɒlɪʃ"))
}

/// Whether a word with a capital is a place, by the word before it. In a title every word has one.
fn is_in_a_place(look: &Look<'_>) -> bool {
    const TO_A_PLACE: &[&str] = &[
        "above", "around", "at", "below", "between", "enter", "entered", "from", "in", "leave", "leaving",
        "left", "near", "of", "outside", "reach", "reached", "through", "to", "towards", "via", "visit",
        "visited",
    ];
    let is_title = look.is_capital_at(-1) && !look.kind_at(-2).is_empty();
    look.is_capital()
        && look.before(TO_A_PLACE)
        && !is_title
        && !is_article(look.kind_at(1))
        && look.kind_at(1) != "PRP"
}

/// The town, and what is done with books.
pub(super) fn reading(look: &Look<'_>) -> Option<Way> {
    const IN_TOWN: &[&str] = &[
        "abbey",
        "borough",
        "council",
        "festival",
        "gaol",
        "half",
        "minster",
        "museum",
        "station",
        "university",
    ];
    let is_town = is_in_a_place(look)
        || (look.is_capital() && look.is_capital_at(1) && look.after(IN_TOWN))
        || (look.is_capital() && look.at(1) == "," && look.after_within(2, &["pennsylvania", "berkshire"]));
    is_town.then_some(("ɹˈɛdɪŋ", "ɹˈɛdɪŋ"))
}

/// The town in France. "Nice has a port" can only be about the town, "nice is" can be about both.
pub(super) fn nice(look: &Look<'_>) -> Option<Way> {
    let is_town = (is_in_a_place(look) && !is_noun_in_small_letters(look, 1))
        || (look.is_capital() && look.at(1) == "," && look.at(2) == "france")
        || (look.is_capital() && look.kind() == "NNP" && look.after(&["had", "has", "hosted", "lies"]));
    is_town.then_some(("nˈis", "nˈiːs"))
}

fn is_noun_in_small_letters(look: &Look<'_>, place: isize) -> bool {
    is_noun(look.kind_at(place)) && !look.is_capital_at(place)
}

/// The man in the Bible, who had patience.
pub(super) fn job(look: &Look<'_>) -> Option<Way> {
    const HIS: &[&str] =
        &["book", "comforters", "faith", "life", "patience", "story", "sufferings", "trials", "wife"];
    let is_he = look.is_capital() && look.before(&["of", "patient", "poor"]) && look.before_within(4, HIS);
    is_he.then_some(("ʤˈOb", "ʤˈQb"))
}

/// The dictionary has the city in Alabama for every one with a capital.
pub(super) fn mobile(look: &Look<'_>) -> Option<Way> {
    let is_city = (is_in_a_place(look) && !is_noun_in_small_letters(look, 1))
        || (look.is_capital() && (look.after(&["bay"]) || (look.at(1) == "," && look.at(2) == "alabama")));
    Some(if is_city { ("mObˈil", "mQbˈiːl") } else { ("mˈObᵊl", "mˈQbIl") })
}

/// "Her aged parents", and "aged forty" and "aged cheese".
pub(super) fn aged(look: &Look<'_>) -> Option<Way> {
    const RIPE: &[&str] = &[
        "balsamic", "beef", "brandy", "cheddar", "cheese", "cheeses", "gouda", "ham", "leather", "meat",
        "oak", "parmesan", "rum", "spirits", "steak", "vinegar", "whiskey", "whisky", "wine", "wines",
    ];
    let is_number = look.kind_at(1) == "CD" || (look.kind_at(1) == "IN" && look.kind_at(2) == "CD");
    let is_old = (look.kind() == "JJ" || look.before(&["the"])) && !is_number && !look.after(RIPE);
    is_old.then_some(("ˈAʤɪd", "ˈAʤɪd"))
}

/// "His beloved garden", and "beloved by all".
pub(super) fn beloved(look: &Look<'_>) -> Option<Way> {
    let by_somebody = look.after(&["by", "of"]) && !is_article(look.kind_at(-1));
    Some(if by_somebody { ("bəlˈʌvd", "bɪlˈʌvd") } else { ("bəlˈʌvɪd", "bɪlˈʌvɪd") })
}

/// "Blessed are the poor", and "blessed with good weather".
pub(super) fn blessed(look: &Look<'_>) -> Option<Way> {
    let is_holy = (look.is_first() && look.after(&["are", "art", "be", "is"]))
        || ((is_article(look.kind_at(-1)) || look.kind_at(-1) == "JJ" || look.kind() == "JJ")
            && (is_noun(look.kind_at(1)) || look.kind_at(1) == "JJ"))
        || (look.is_capital() && is_noun(look.kind_at(1)) && look.is_capital_at(1));
    is_holy.then_some(("blˈɛsɪd", "blˈɛsɪd"))
}

/// The dictionary has only the old way, in two parts.
pub(super) const CURSED: Way = ("kˈɜɹst", "kˈɜːst");

/// "A learned man", and "a learned habit".
pub(super) fn learned(look: &Look<'_>) -> Option<Way> {
    const OF_LEARNING: &[&str] = &[
        "colleague",
        "counsel",
        "doctor",
        "friend",
        "friends",
        "journal",
        "journals",
        "judge",
        "professor",
        "public",
        "scholar",
        "scholars",
        "societies",
        "society",
        "treatise",
        "treatises",
    ];
    let is_wise = (is_article(look.kind_at(-1)) || matches!(look.kind_at(-1), "JJ" | "RB" | "CC"))
        && (look.after(OF_LEARNING) || look.after(PERSONS));
    is_wise.then_some(("lˈɜɹnɪd", "lˈɜːnɪd"))
}
