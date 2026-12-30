//! Several sentences of a paragraph that are said in one go: they come as one sound, and each is taken out of
//! it as soon as it is certain where it ends.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use readaloud_core::speech::{Lacks, SpeechError, Stop, Written};
use readaloud_word_times::{Said, WordTimes};

use crate::{SAMPLE_RATE, cut};

/// Where a sentence is over is looked for again when so much more sound is there, or any after so long.
const LOOK_EVERY: usize = SAMPLE_RATE as usize / 4;
pub(crate) const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// One of the sentences.
#[derive(Debug, Clone)]
pub(crate) struct Sentence {
    /// As it stands in the text, and what else decides how it is said.
    pub text: String,
    pub manner: String,
    /// As the engine is given it.
    pub written: String,
    /// Where its words are in the text, and their sounds.
    pub words: Vec<Range<usize>>,
    pub sounds: Vec<String>,
}

impl Sentence {
    pub fn new(text: &str, manner: String, written: Written) -> Self {
        let (words, sounds) = written.words.into_iter().unzip();
        Self { text: text.to_string(), manner, written: written.text, words, sounds }
    }
}

/// Why the sound ends before its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Broken {
    /// Nobody wanted the rest.
    LeftOff,
    /// It may do better when it is asked again.
    Failed(String),
    Unavailable {
        lacks: Lacks,
        reason: String,
    },
    VoiceFile {
        path: PathBuf,
        reason: String,
    },
}

impl From<Broken> for SpeechError {
    fn from(broken: Broken) -> Self {
        match broken {
            Broken::LeftOff => Self::Stopped,
            Broken::Failed(reason) => Self::Model(reason),
            Broken::Unavailable { lacks, reason } => Self::Unavailable { lacks, reason },
            Broken::VoiceFile { path, reason } => Self::ModelFile { path, reason },
        }
    }
}

/// What was said in one go, to look at.
#[derive(Debug, Clone)]
pub struct InOneGo {
    /// As the engine made it.
    pub sound: Vec<f32>,
    /// Each sentence, with the sample that it was found to end with.
    pub sentences: Vec<(String, usize)>,
}

pub(crate) struct Run {
    pub voice: String,
    /// Which way of saying it this is, from 0 on.
    pub take: u32,
    pub sentences: Vec<Sentence>,
    /// Asked, nothing more is made of it.
    pub stop: Stop,
    made: Mutex<Made>,
    changed: Condvar,
}

#[derive(Default)]
struct Made {
    sound: Vec<f32>,
    /// The sample that each sentence ends with, of those where that is known.
    ends: Vec<usize>,
    /// How much sound there was when that was looked for last, and when it was.
    looked: usize,
    looked_at: Option<Instant>,
    since: Option<Instant>,
    /// How long the engine was at it.
    took: Option<Duration>,
    /// What the engine was given at a time, and the sample that the sound of it ends with. More than one only of
    /// a sentence that is too long by itself.
    pieces: Vec<(String, usize)>,
    over: Option<Result<(), Broken>>,
}

/// What there is of a sentence.
#[derive(Debug, PartialEq)]
pub(crate) enum Look {
    /// All of it.
    Whole(Vec<f32>),
    /// Its beginning, with the words that are certain to be over. The last word is not among them: only when
    /// the next sentence has begun it is known where that ends.
    Part {
        sound: Vec<f32>,
        said: Vec<Said>,
    },
    /// Nothing more than at the last look.
    NoMore,
    Broken(Broken),
}

impl Run {
    pub fn new(voice: &str, take: u32, sentences: Vec<Sentence>) -> Self {
        Self {
            voice: voice.to_string(),
            take,
            sentences,
            stop: Stop::default(),
            made: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    /// What the engine is given.
    pub fn text(&self) -> String {
        self.sentences.iter().map(|sentence| sentence.written.as_str()).collect::<Vec<_>>().join(" ")
    }

    fn made(&self) -> MutexGuard<'_, Made> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The engine is at it from now on.
    pub fn begins(&self) {
        self.made().since = Some(Instant::now());
    }

    pub fn add(&self, sound: &[f32]) {
        self.made().sound.extend_from_slice(sound);
        self.changed.notify_all();
    }

    /// All of the sound of this piece has been added.
    pub fn end_piece(&self, piece: &str) {
        let mut made = self.made();
        let end = made.sound.len();
        made.pieces.push((piece.to_string(), end));
    }

    /// What was given to the engine at a time, each with its sound.
    pub fn pieces(&self) -> Vec<(String, Vec<f32>)> {
        let made = self.made();
        let mut from = 0;
        let piece = |(text, end): &(String, usize)| {
            (text.clone(), made.sound[std::mem::replace(&mut from, *end)..*end].to_vec())
        };
        made.pieces.iter().map(piece).collect()
    }

    pub fn end(&self, how: Result<(), Broken>) {
        let mut made = self.made();
        made.took = made.since.map(|since| since.elapsed());
        made.over = Some(how);
        drop(made);
        self.changed.notify_all();
    }

    pub fn is_over(&self) -> bool {
        self.made().over.is_some()
    }

    /// How much sound has been made for each second that the engine has worked.
    pub fn quickness(&self) -> f64 {
        let made = self.made();
        let seconds = made.sound.len() as f64 / f64::from(SAMPLE_RATE);
        let took = made.took.or_else(|| made.since.map(|since| since.elapsed()));
        took.map_or(0.0, |took| seconds / took.as_secs_f64().max(0.001))
    }

    /// Whether the sentence `at` is there, or will be.
    pub fn can_give(&self, at: usize, times: &WordTimes) -> bool {
        let mut made = self.made();
        match made.over {
            None => !self.stop.is_asked(),
            Some(Ok(())) => true,
            Some(Err(_)) => {
                self.find_ends(&mut made, at, times);
                made.ends.len() > at
            }
        }
    }

    pub fn look(&self, at: usize, times: &WordTimes) -> Look {
        let mut made = self.made();
        let new = made.sound.len() - made.looked;
        let is_long_ago = made.looked_at.is_none_or(|looked| looked.elapsed() >= LOOK_AGAIN);
        // In a long sentence less often: each look goes over all of it.
        let is_enough = new >= LOOK_EVERY.max(made.looked / 16);
        let is_more = made.over.is_some() || is_enough || (new > 0 && is_long_ago);
        if made.ends.len() <= at && !is_more {
            return Look::NoMore;
        }
        let said = self.find_ends(&mut made, at, times);
        if let Some(end) = made.ends.get(at) {
            let from = at.checked_sub(1).map_or(0, |before| made.ends[before]);
            let mut sound = made.sound[from..*end].to_vec();
            soften(&mut sound, from > 0, *end < made.sound.len());
            return Look::Whole(sound);
        }
        if let Some(Err(broken)) = &made.over {
            return Look::Broken(broken.clone());
        }
        match said {
            // What comes before it is not over yet.
            _ if made.ends.len() < at => Look::NoMore,
            None => Look::NoMore,
            Some(mut said) => {
                said.truncate(self.sentences[at].sounds.len().saturating_sub(1));
                let from = at.checked_sub(1).map_or(0, |before| made.ends[before]);
                let mut sound = made.sound[from..].to_vec();
                soften(&mut sound, from > 0, false);
                Look::Part { sound, said }
            }
        }
    }

    /// Finds where the sentences end, up to `at` if there is enough sound. Returns the words that have been
    /// said of the first one that goes on.
    fn find_ends(&self, made: &mut Made, at: usize, times: &WordTimes) -> Option<Vec<Said>> {
        let is_whole = made.over == Some(Ok(()));
        made.looked = made.sound.len();
        made.looked_at = Some(Instant::now());
        while made.ends.len() <= at {
            let first = made.ends.len();
            let begins = made.ends.last().copied().unwrap_or(0);
            let sound = &made.sound[begins..];
            if first + 1 == self.sentences.len() && is_whole {
                made.ends.push(made.sound.len());
                return None;
            }
            let left = &self.sentences[first..];
            let sounds: Vec<&str> =
                left.iter().flat_map(|sentence| &sentence.sounds).map(String::as_str).collect();
            let said =
                if is_whole { times.of(sound, SAMPLE_RATE, &sounds) } else { certain(sound, &sounds, times) };
            let count = left[0].sounds.len();
            // The next sentence has begun, and its first word is over.
            let (Some(last), Some(next)) =
                (count.checked_sub(1).and_then(|last| said.get(last)), said.get(count))
            else {
                return Some(said);
            };
            let cut = cut::between(sound, SAMPLE_RATE, *last, *next);
            // Nearly always there is a pause. Where there seems to be none, the first word of the next sentence was
            // found in the last sound of this one, as "I" is in "reply", because it has not been said yet.
            let more = left[1].sounds.len().min(WORDS_WITHOUT_A_PAUSE);
            if !is_whole && !cut.is_pause && said.len() < count + more {
                return Some(said);
            }
            made.ends.push(begins + cut.at);
        }
        None
    }

    /// Waits until there is more sound than `than` samples, or no more to come, or for `patience`, or until
    /// it is asked to `stop`.
    pub fn wait(self: &Arc<Self>, than: usize, patience: Duration, stop: &Stop) {
        let waking = self.clone();
        let wake = move || {
            drop(waking.made());
            waking.changed.notify_all();
        };
        let nothing_new =
            |made: &mut Made| made.sound.len() <= than && made.over.is_none() && !stop.is_asked();
        stop.during(wake, || drop(self.changed.wait_timeout_while(self.made(), patience, nothing_new)));
    }

    pub fn samples(&self) -> usize {
        self.made().sound.len()
    }

    /// Its sound, and where each of its sentences was found to end.
    pub fn as_cut(&self) -> InOneGo {
        let made = self.made();
        let texts = self.sentences.iter().map(|sentence| sentence.text.clone());
        InOneGo { sound: made.sound.clone(), sentences: texts.zip(made.ends.iter().copied()).collect() }
    }
}

/// Nobody says more sounds than this in a second, and most say half as many. Where there are more words to
/// choose from than can have been said, some of them are found in anything.
const SOUNDS_A_SECOND: f64 = 20.0;
/// Two looks have to agree on a word, one of them with so much less of the sound; and so exactly.
const LESS: usize = SAMPLE_RATE as usize / 5;
const AGREE_MS: u32 = 60;
/// So many words of the next sentence have to be certain where there is no pause before them.
const WORDS_WITHOUT_A_PAUSE: usize = 3;
/// Two words in a row take no less than this for each of their sounds, whoever speaks. Of 482 sentences that
/// had all of their words one had two that seemed to take less, and of 33 in which some were left out 30 did
/// (docs/results/helper.md).
const SHORTEST_MS: usize = 22;

/// The words that have been said by now, and when, as far as that is certain.
fn certain(sound: &[f32], sounds: &[&str], times: &WordTimes) -> Vec<Said> {
    let look = |sound: &[f32]| {
        let most = (sound.len() as f64 / f64::from(SAMPLE_RATE) * SOUNDS_A_SECOND) as usize;
        let mut said = 0;
        let can_be = |word: &&&str| {
            said += count_sounds(word);
            said <= most
        };
        let count = sounds.iter().take_while(can_be).count();
        times.so_far(sound, SAMPLE_RATE, &sounds[..count])
    };
    let (more, less) = (look(sound), look(&sound[..sound.len().saturating_sub(LESS)]));
    let agree = |(one, other): &(&Said, &Said)| {
        one.start_ms.abs_diff(other.start_ms) <= AGREE_MS && one.end_ms.abs_diff(other.end_ms) <= AGREE_MS
    };
    let count = more.iter().zip(&less).take_while(agree).count();
    // Words that have not been said yet can be found at the end of the last one, in no time at all.
    let count = hurried(&more[..count], sounds).next().unwrap_or(count);
    more[..count].to_vec()
}

/// The words of a sentence that seem to be left out: the sound has no time for them.
pub(crate) fn left_out(said: &[Said], sounds: &[&str]) -> Vec<Said> {
    hurried(said, sounds).map(|at| said[at]).collect()
}

/// The first of each two words in a row for which there is less time than anybody needs to say them: they were
/// not said, or not yet.
fn hurried<'a>(said: &'a [Said], sounds: &'a [&str]) -> impl Iterator<Item = usize> + 'a {
    (0..said.len()).filter(|at| {
        let two = *at..(at + 2).min(said.len());
        let sounds: usize = sounds[two.clone()].iter().map(|word| count_sounds(word)).sum();
        let took: u32 = said[two].iter().map(|word| word.end_ms - word.start_ms).sum();
        (took as usize) < sounds * SHORTEST_MS
    })
}

/// Marks of stress and length are no sounds.
fn count_sounds(word: &str) -> usize {
    word.chars().filter(|sound| !matches!(sound, 'ˈ' | 'ˌ' | 'ː')).count()
}

/// Where a sound is cut out of another it begins and ends without a click, also when it is not quiet there.
fn soften(sound: &mut [f32], begins: bool, ends: bool) {
    let steps = (SAMPLE_RATE as usize / 200).min(sound.len());
    let up = |at: usize| (at as f32 + 0.5) / steps as f32;
    if begins {
        sound.iter_mut().take(steps).enumerate().for_each(|(at, sample)| *sample *= up(at));
    }
    if ends {
        sound.iter_mut().rev().take(steps).enumerate().for_each(|(at, sample)| *sample *= up(at));
    }
}
