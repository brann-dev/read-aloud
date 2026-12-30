//! What can speak, and a person can choose between: on the screen these are "sets of voices".
//!
//! A [`Level`] is something that speaks, with all that the rest of the app has to know of it before
//! it is there: its files, its voices, and how much it asks of the computer. The first in [`all`],
//! [`STANDARD`], comes with every install. The others are fetched when somebody wants them. They are
//! called levels here from the time when each was a better copy of the same voices.
//!
//! Another engine is one more entry in the list. It has files, voices and an [`Opener`] of its own.
//! What else it takes is in docs/architecture.md, "Sets of voices". Those that work on a graphics card are
//! not in [`all`]: `readaloud_voices::levels` puts them into it.

use std::path::Path;
use std::sync::Arc;

use crate::models::{self, Asset};
use crate::pace::Pace;
use crate::runtime::OnnxRuntime;
use crate::speech::kokoro::{self, Fallbacks, Kokoro, KokoroFiles};
use crate::speech::phonon::{self, Phonon, PhononFiles};
use crate::speech::{Lacks, OwnWords, SpeechEngine, SpeechError, Voice};

/// The level that is always there. It cannot be removed, and is what a first run fetches.
pub const STANDARD: &str = "standard";
/// Other voices, which read in a way of their own: Phonon.
pub const STORYTELLER: &str = "storyteller";
/// The voices of the standard one in full detail.
pub const BETTER: &str = "better";

/// What a level is opened with.
#[derive(Clone, Copy)]
pub struct Given<'a> {
    /// The folder that the files of all levels are kept in.
    pub files: &'a Path,
    /// ONNX Runtime's library file.
    pub library: &'a Path,
    /// How many processor threads one sentence may use.
    pub threads: usize,
    /// The words that the person has said how to say. Every level says them so, whatever is put into
    /// the list later.
    pub own_words: &'a Arc<OwnWords>,
    /// Is told what becomes of the engine while it is open. Only one that works on a graphics card has
    /// anything to tell.
    pub news: &'a OnNews,
}

/// What an engine tells of itself, unasked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// Somebody waits for it, and it takes some seconds until it can speak: the voices are being put on the
    /// graphics card. The `first` time on this computer that is a quarter of a minute and more.
    GettingReady { first: bool },
    /// That is over, one way or the other.
    Ready,
    /// It can say nothing any more ([`SpeechError::Unavailable`]).
    Unavailable { lacks: Lacks, reason: String },
}

pub type OnNews = Arc<dyn Fn(News) + Send + Sync>;

pub type Opener = Arc<dyn Fn(&Given<'_>) -> Result<Arc<dyn SpeechEngine>, SpeechError> + Send + Sync>;

#[derive(Clone)]
pub struct Level {
    /// What the settings and the library call it. It is never another one once it was released.
    pub id: &'static str,
    /// What its engine calls itself ([`SpeechEngine::id`]), to be known before it was opened.
    pub engine: String,
    /// Its own files. What it shares with [`STANDARD`] is not among them: that is there.
    pub assets: Vec<Asset>,
    /// In the order to offer them.
    pub voices: Vec<Voice>,
    /// Whether it tells when each word is said. The words are not marked where it does not.
    pub tells_words: bool,
    pub needs: Needs,
    pub cost: Cost,
    pub open: Opener,
}

/// What a level has to have on a computer to speak at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// What every computer has.
    Processor,
    /// A graphics card with so much memory for it (in MB of 1,048,576 bytes).
    Card { memory_mb: u64 },
}

/// How much work it is to speak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    /// For the same speech, where that of [`STANDARD`] is 1. Means nothing for a level that needs a
    /// [card](Needs::Card): how fast the processor is does not tell how fast that is.
    pub beside_standard: f64,
    /// For a second that is heard at twice the speed, where one at normal speed is 1.
    pub at_double: f64,
}

impl Level {
    pub fn bytes(&self) -> u64 {
        self.assets.iter().map(|asset| asset.bytes).sum()
    }

    pub fn is_here(&self, root: &Path) -> bool {
        models::missing(&self.assets, root).is_empty()
    }

    /// The bytes that are here, also of a download that was broken off.
    pub fn arrived(&self, root: &Path) -> u64 {
        self.assets.iter().map(|asset| asset.arrived(root)).sum()
    }
}

/// How many threads to give one sentence on this computer: as many as it runs at once, four at
/// most. More threads than that halves the speed; on two cores that each run two threads, four is
/// as fast as two (docs/results/speech-engines.md).
pub fn sensible_threads() -> usize {
    std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 4)
}

/// In the order to offer them.
pub fn all() -> Vec<Level> {
    let kokoro = |id, model: &'static str, assets, beside_standard| Level {
        id,
        engine: kokoro::id(Path::new(model)),
        assets,
        voices: kokoro::catalogue().collect(),
        tells_words: true,
        needs: Needs::Processor,
        // The work follows the length of what is heard, however fast it is said.
        cost: Cost { beside_standard, at_double: 1.0 },
        open: Arc::new(move |given: &Given<'_>| {
            let runtime = OnnxRuntime::load(given.library)?;
            let folder = given.files.join(models::KOKORO_FOLDER);
            let files = KokoroFiles { model: folder.join(model), voices: folder.join("voices") };
            let kokoro = Kokoro::load(&files, runtime, Fallbacks::guessing()?, given.threads)?;
            Ok(Arc::new(kokoro.with_own_words(given.own_words.clone())))
        }),
    };
    let storyteller = Level {
        id: STORYTELLER,
        engine: phonon::id(),
        assets: models::phonon(),
        voices: phonon::catalogue().collect(),
        tells_words: true,
        needs: Needs::Processor,
        // It speaks at one pace, and what is heard at twice that is half of what was made.
        cost: Cost { beside_standard: PHONON_BESIDE_STANDARD, at_double: 2.0 },
        open: Arc::new(|given: &Given<'_>| {
            let folder = given.files.join(models::PHONON_FOLDER);
            let files = PhononFiles {
                config: folder.join("config.json"),
                tokenizer: folder.join("tokenizer.json"),
                model: folder.join(models::PHONON_MODEL),
                voices: folder.join("voices"),
            };
            let phonon = Phonon::load(&files, Fallbacks::guessing()?, given.threads)?;
            Ok(Arc::new(phonon.with_own_words(given.own_words.clone())))
        }),
    };
    vec![
        kokoro(STANDARD, models::KOKORO_MODEL, models::kokoro(), 1.0),
        storyteller,
        // Not the one of 16 bits, which is as fast and half as large: one sentence in eight came out
        // silent (docs/results/speech-engines.md).
        kokoro(BETTER, models::KOKORO_FULL_MODEL, models::kokoro_full(), FULL_BESIDE_STANDARD),
    ]
}

/// On processors of the last ten years 1.2 with four threads, 1.3 with two and 1.4 with one; on
/// older ones both take about as long (docs/results/speech-engines.md).
const FULL_BESIDE_STANDARD: f64 = 1.3;
/// With four threads 0.47, on a slow computer 0.40 (the same file).
const PHONON_BESIDE_STANDARD: f64 = 0.45;

/// Who reads in this level to somebody who has chosen these voices, the last one first: the voice that was
/// chosen last of those that it has. If there is none, the one that is most like the one that read before:
/// of the same kind and with the same accent, and rather of the same kind than with the same accent.
pub fn voice_for<'a>(levels: &[Level], level: &'a Level, chosen: &[String]) -> Option<&'a Voice> {
    let of = |level: &'a Level, id: &String| level.voices.iter().find(|voice| voice.id == *id);
    if let Some(voice) = chosen.iter().find_map(|id| of(level, id)) {
        return Some(voice);
    }
    let known = |id: &String| levels.iter().flat_map(|level| &level.voices).find(|voice| voice.id == *id);
    let last = chosen.iter().find_map(known);
    let likeness = |voice: &Voice| {
        last.map_or(0, |last| {
            2 * u8::from(voice.speaker == last.speaker) + u8::from(voice.accent == last.accent)
        })
    };
    // The first of those that are the most alike, and `max_by_key` gives the last.
    level.voices.iter().rev().max_by_key(|voice| likeness(voice))
}

/// How well a computer keeps up with somebody who listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Keeps {
    /// It speaks slower than somebody listens: the reading stops to catch up again and again.
    Not,
    /// There may be a wait when the computer has something else to do as well.
    Just,
    Well,
}

/// How a level suits this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    /// Listening at normal speed, and at twice that.
    pub normal: Keeps,
    pub double: Keeps,
    /// It was heard to speak. Otherwise this is an estimate, from how fast another level speaks.
    pub measured: bool,
}

/// How long a level's work takes of the time that somebody listens at normal speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    pub of_time: f64,
    pub measured: bool,
}

/// What `pace` tells of a level, by the id of its engine; or what another level's tells of it, where both
/// have the processor do the work. `None` until enough was spoken.
pub fn share(levels: &[Level], level: &Level, pace: impl Fn(&str) -> Pace) -> Option<Share> {
    if let Some(of_time) = pace(&level.engine).share() {
        return Some(Share { of_time, measured: true });
    }
    let by_the_processor = |level: &&Level| level.needs == Needs::Processor;
    if !by_the_processor(&level) {
        return None;
    }
    levels.iter().filter(by_the_processor).find_map(|other| {
        let of_time = pace(&other.engine).share()? / other.cost.beside_standard * level.cost.beside_standard;
        Some(Share { of_time, measured: false })
    })
}

impl Share {
    pub fn fit(self, cost: Cost) -> Fit {
        Fit {
            normal: self.keeps(self.of_time),
            double: self.keeps(self.of_time * cost.at_double),
            measured: self.measured,
        }
    }

    fn keeps(self, of_time: f64) -> Keeps {
        let off = if self.measured { 1.0 } else { ESTIMATE_OFF };
        if of_time * off <= WELL {
            Keeps::Well
        } else if of_time / off <= 1.0 {
            Keeps::Just
        } else {
            Keeps::Not
        }
    }
}

/// With a third of the time to spare the reading does not notice what else the computer does.
const WELL: f64 = 0.67;
/// An estimate can be so many times off either way: from 1.04 to 1.6 for the full Kokoro.
const ESTIMATE_OFF: f64 = 1.25;

#[cfg(test)]
mod tests {
    use super::*;

    fn paced(share: f64) -> Pace {
        let mut pace = Pace::default();
        pace.note(100_000, (100_000.0 * share) as u64);
        pace
    }

    #[test]
    fn the_first_is_the_standard_one_and_every_id_and_file_is_there_once() {
        let levels = all();
        assert_eq!((levels[0].id, levels[0].cost.beside_standard), (STANDARD, 1.0));
        for (at, level) in levels.iter().enumerate() {
            for other in &levels[..at] {
                assert_ne!(level.id, other.id);
                assert_ne!(level.engine, other.engine, "what one has spoken is not taken for the other's");
                let shared = |asset: &&Asset| other.assets.iter().any(|known| known.file == asset.file);
                assert_eq!(
                    level.assets.iter().find(shared),
                    None,
                    "removing one would take it from the other"
                );
            }
            assert!(!level.voices.is_empty() && level.bytes() > 0, "{}", level.id);
        }
    }

    fn level(id: &str) -> Level {
        all().into_iter().find(|level| level.id == id).unwrap()
    }

    #[test]
    fn a_voice_is_known_by_its_id_whatever_level_it_is_in() {
        let mut known: Vec<Voice> = Vec::new();
        for voice in all().into_iter().flat_map(|level| level.voices) {
            if let Some(same) = known.iter().find(|known| known.id == voice.id) {
                assert_eq!(same, &voice, "one id is one voice");
            }
            known.push(voice);
        }
    }

    #[test]
    fn who_reads_is_who_was_chosen_last_in_that_level_and_else_who_is_like_the_one_before() {
        let levels = all();
        let who = |id: &str, chosen: &[&str]| {
            let chosen: Vec<String> = chosen.iter().map(|id| (*id).to_string()).collect();
            voice_for(&levels, &level(id), &chosen).unwrap().name.clone()
        };
        assert_eq!(who(STANDARD, &["af_heart"]), "Heart");
        assert_eq!(who(BETTER, &["bf_emma"]), "Emma", "the same voices, and so the same choice");
        // A set that nobody has chosen from yet.
        assert_eq!(who(STORYTELLER, &["af_heart"]), "Hadley", "an American woman");
        assert_eq!(who(STORYTELLER, &["bm_george"]), "Edwin", "a British man");
        // One that somebody has.
        assert_eq!(who(STORYTELLER, &["bm_george", "ph_hadley", "af_heart"]), "Hadley");
        assert_eq!(who(STANDARD, &["ph_hadley", "bm_george", "af_heart"]), "George");
        // Of a voice that is no more, and of none at all.
        assert_eq!(who(STANDARD, &["gone", "ph_edwin"]), "George");
        assert_eq!(who(STANDARD, &[]), "Heart");
    }

    /// What was spoken is kept by the engine's id: with other rules for how words are said it is another.
    #[test]
    fn every_level_says_which_rules_it_reads_by() {
        for level in all() {
            let (_, reading) = level.engine.rsplit_once('-').unwrap();
            assert!(
                reading.strip_prefix("read").is_some_and(|n| n.parse::<u32>().is_ok()),
                "{}",
                level.engine
            );
        }
    }

    #[test]
    fn what_is_here_is_told_from_what_was_broken_off() {
        let root = std::env::temp_dir().join(format!("readaloud-level-{}", std::process::id()));
        let mut level = level(BETTER);
        level.assets[0].bytes = 4;
        assert_eq!((level.is_here(&root), level.arrived(&root)), (false, 0));
        let folder = root.join(models::KOKORO_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("model.onnx.part"), "abc").unwrap();
        assert_eq!((level.is_here(&root), level.arrived(&root)), (false, 3));
        std::fs::write(folder.join("model.onnx"), "abcd").unwrap();
        assert_eq!((level.is_here(&root), level.arrived(&root)), (true, 4));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_level_that_was_heard_goes_by_that_and_another_by_what_it_costs_beside_it() {
        let mut levels = all();
        levels[1].cost.beside_standard = 2.0;
        let (standard, better) = (levels[0].engine.clone(), levels[1].engine.clone());
        let nothing = |_: &str| Pace::default();
        assert_eq!(share(&levels, &levels[1], nothing), None);

        let first = |id: &str| if id == standard { paced(0.3) } else { Pace::default() };
        assert_eq!(share(&levels, &levels[0], first), Some(Share { of_time: 0.3, measured: true }));
        assert_eq!(share(&levels, &levels[1], first), Some(Share { of_time: 0.6, measured: false }));
        // And the other way round, where only the better one has spoken since the start.
        let second = |id: &str| if id == better { paced(0.5) } else { Pace::default() };
        assert_eq!(share(&levels, &levels[0], second), Some(Share { of_time: 0.25, measured: false }));
    }

    #[test]
    fn what_a_card_does_and_what_the_processor_does_say_nothing_of_each_other() {
        let mut levels = all();
        levels[1].needs = Needs::Card { memory_mb: 2000 };
        let (standard, on_a_card) = (levels[0].engine.clone(), levels[1].engine.clone());
        let spoken = |engine: String| move |id: &str| if id == engine { paced(0.3) } else { Pace::default() };
        assert_eq!(share(&levels, &levels[1], spoken(standard)), None);
        let measured = Some(Share { of_time: 0.3, measured: true });
        assert_eq!(share(&levels, &levels[1], spoken(on_a_card.clone())), measured);
        assert_eq!(share(&levels, &levels[0], spoken(on_a_card)), None);
    }

    #[test]
    fn it_keeps_up_while_the_work_takes_less_time_than_the_listening() {
        let cost = Cost { beside_standard: 1.0, at_double: 1.0 };
        let keeps = |of_time| Share { of_time, measured: true }.fit(cost).normal;
        assert_eq!([0.2, 0.6, 0.8, 0.99, 1.1].map(keeps), {
            use Keeps::*;
            [Well, Well, Just, Just, Not]
        });
        // At twice the speed there is half the time, where the work does not get less with it.
        let whole = Cost { at_double: 2.0, ..cost };
        let fit = Share { of_time: 0.55, measured: true }.fit(whole);
        assert_eq!((fit.normal, fit.double), (Keeps::Well, Keeps::Not));
    }

    #[test]
    fn an_estimate_promises_less_and_refuses_less_than_what_was_measured() {
        let cost = Cost { beside_standard: 1.2, at_double: 1.0 };
        let both = |of_time| [true, false].map(|measured| Share { of_time, measured }.fit(cost).normal);
        assert_eq!(both(0.65), [Keeps::Well, Keeps::Just]);
        assert_eq!(both(1.05), [Keeps::Not, Keeps::Just]);
        assert_eq!(both(0.3), [Keeps::Well; 2]);
        assert_eq!(both(2.0), [Keeps::Not; 2]);
    }
}
