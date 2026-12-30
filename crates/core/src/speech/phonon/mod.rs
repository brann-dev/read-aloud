//! Phonon 31M English, run in its makers' own runtime.
//!
//! It is handed text and says it as it sees fit: which sounds a word has, how long each lasts and where
//! the voice goes up. So three things are done here that Kokoro does by itself or does not need:
//!
//! - **The text is in words** before it gets there (`kokoro::written_out`), so that a year, a price
//!   or "St." is said as the app says it everywhere, and the person's own words as they spelled them.
//! - **When each word is said** is found in the sound afterwards (`readaloud_word_times`).
//! - **Another speed** is made of the finished sound (`speech::stretch`). The network can be asked to
//!   speak faster, and gets to 1.2 times at best.
//!
//! What it gets are Kokoro's sounds only to find the words by. How they are said is Phonon's own.

mod model;
mod tokens;

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, Instant};

use readaloud_word_times::WordTimes;

use self::model::{Heard, Model, More};
use super::stretch::Stretch;
use crate::pauses;
use crate::runtime;
use crate::speech::kokoro::Fallbacks;
use crate::speech::kokoro::phonemes::{Phonemizer, Written};
use crate::speech::{
    Accent, OwnWords, Piece, Speaker, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice,
    WordTiming, speak_unless_stopped,
};

/// Of the time that somebody waits, so much goes to speaking, and the rest to finding the words.
const SPEAKING: f64 = 0.85;
/// No piece is shorter than this when it is heard: the next one is made meanwhile.
const LEAST: Duration = Duration::from_millis(1500);
/// A sentence that does not come to an end is begun again so many times, each time a little otherwise.
const TRIES: u64 = 3;

/// Another number whenever something else is made of the same text than before, but for what Kokoro's
/// rules make of it, which have a number of their own. It is part of the engine's id, by which speech
/// that is kept is known.
const MANNER: u32 = 1;

/// The voices that the app offers, in the order to offer them.
///
/// The last column makes them equally loud: the decibels that bring each to -21 LUFS, as with Kokoro's.
const CATALOGUE: &[(&str, &str, Accent, Speaker, f32)] = &[
    ("ph_edwin", "Edwin", Accent::British, Speaker::Man, 0.0),
    ("ph_hadley", "Hadley", Accent::American, Speaker::Woman, 1.7),
    ("ph_reuben", "Reuben", Accent::British, Speaker::Man, 1.3),
    ("ph_everly", "Everly", Accent::American, Speaker::Woman, 1.6),
    ("ph_miles", "Miles", Accent::American, Speaker::Man, 2.5),
    ("ph_bryony", "Bryony", Accent::British, Speaker::Woman, 1.5),
    ("ph_preston", "Preston", Accent::American, Speaker::Man, 1.3),
    ("ph_imogen", "Imogen", Accent::British, Speaker::Woman, 0.4),
    ("ph_hugh", "Hugh", Accent::British, Speaker::Man, -0.5),
    ("ph_harper", "Harper", Accent::American, Speaker::Woman, 1.1),
    ("ph_sterling", "Sterling", Accent::American, Speaker::Man, 0.6),
    ("ph_tilly", "Tilly", Accent::British, Speaker::Woman, 1.2),
];

pub fn catalogue() -> impl Iterator<Item = Voice> {
    CATALOGUE.iter().map(|&(id, name, accent, speaker, _)| Voice {
        id: id.to_string(),
        name: name.to_string(),
        accent,
        speaker,
    })
}

/// What the engine calls itself: to be known before it has been opened too.
pub fn id() -> String {
    format!("phonon-31m-en-q8-{MANNER}-read{}", crate::speech::kokoro::READING)
}

/// Where Phonon's files are.
#[derive(Debug, Clone)]
pub struct PhononFiles {
    pub config: PathBuf,
    pub tokenizer: PathBuf,
    pub model: PathBuf,
    /// A folder of voice files named `ID.safetensors`.
    pub voices: PathBuf,
}

pub struct Phonon {
    id: String,
    model: Model,
    voices: Vec<Voice>,
    folder: PathBuf,
    /// The voices that have spoken since the engine was opened.
    heard: Mutex<HashMap<String, Arc<Heard>>>,
    phonemizer: Mutex<Phonemizer>,
    times: WordTimes,
    own: Arc<OwnWords>,
}

/// Says how many processor threads a sentence may use, for every engine of this kind that is opened; what
/// is said first counts. **To be called before the program has a second thread**: the runtime under it
/// puts the number into the environment, where a system's library may be reading on another thread, and
/// on Linux that can end the program.
pub fn use_threads(threads: usize) {
    static SAID: Once = Once::new();
    SAID.call_once(|| xn::set_num_threads(threads.max(1)));
}

impl Phonon {
    /// Opens the model; the voices are listened to when they are first asked for. `threads` is how many
    /// processor threads one sentence may use, unless [`use_threads`] has said so before.
    pub fn load(files: &PhononFiles, fallbacks: Fallbacks, threads: usize) -> Result<Self, SpeechError> {
        use_threads(threads);
        // The runtime would keep a second copy of the weights for each thread that has spoken, as long as
        // that thread is there: up to 256 MB, also of an engine that was closed. Without, it takes 6% longer.
        xn_gemm::packed_cache::set_budget_mb(0);
        let failed = |reason: String| SpeechError::ModelFile { path: files.model.clone(), reason };
        let model = Model::open(&files.config, &files.tokenizer, &files.model).map_err(failed)?;
        let has_file = |voice: &Voice| voice_file(&files.voices, &voice.id).is_file();
        let voices: Vec<Voice> = catalogue().filter(has_file).collect();
        let Some(first) = voices.first().map(|voice| voice.id.clone()) else {
            return Err(SpeechError::NoVoices(files.voices.clone()));
        };
        let phonon = Self {
            id: id(),
            model,
            voices,
            folder: files.voices.clone(),
            heard: Mutex::default(),
            phonemizer: Mutex::new(Phonemizer::new(fallbacks.american, fallbacks.british)?),
            times: WordTimes::new(),
            own: Arc::default(),
        };
        // To nobody: whatever is wrong with the files shows here, and not in the middle of a book.
        phonon.speak("One.", &first, Speed::NORMAL)?;
        Ok(phonon)
    }

    /// From now on it says the words of this list as the list has it, whatever is put into it.
    #[must_use]
    pub fn with_own_words(self, own: Arc<OwnWords>) -> Self {
        Self { own, ..self }
    }

    fn voice(&self, id: &str) -> Result<&Voice, SpeechError> {
        let known = self.voices.iter().find(|voice| voice.id == id);
        known.ok_or_else(|| SpeechError::UnknownVoice(id.to_string()))
    }

    fn heard(&self, voice: &Voice) -> Result<Arc<Heard>, SpeechError> {
        let known = || self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(heard) = known().get(&voice.id) {
            return Ok(heard.clone());
        }
        let path = voice_file(&self.folder, &voice.id);
        let heard = self.model.hear(&path).map_err(|reason| SpeechError::VoiceFile { path, reason })?;
        let heard = Arc::new(heard);
        known().insert(voice.id.clone(), heard.clone());
        Ok(heard)
    }

    fn sentence(&self, written: Written, voice: &str, speed: Speed) -> Result<Spoken<'_>, SpeechError> {
        let voice = self.voice(voice)?;
        let text = spoken(&written.text);
        let sentence = self.model.begin(&text, 0).map_err(SpeechError::Model)?;
        Ok(Spoken {
            phonon: self,
            voice: voice.clone(),
            gain: gain_of(&voice.id),
            speed,
            is_silent: !text.contains(char::is_alphanumeric),
            text,
            words: written.words,
            sentence,
            tries: 1,
            sound: Vec::new(),
            given: Given::default(),
            stretch: Some(Stretch::new(speed.factor(), self.model.sample_rate())),
            over: false,
        })
    }
}

impl SpeechEngine for Phonon {
    fn id(&self) -> &str {
        &self.id
    }

    fn sample_rate(&self) -> u32 {
        self.model.sample_rate()
    }

    fn voices(&self) -> &[Voice] {
        &self.voices
    }

    fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        speak_unless_stopped(self, text, voice, speed, &Stop::default())
    }

    fn begin<'a>(
        &'a self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        let accent = self.voice(voice)?.accent;
        let written = {
            let phonemizer = self.phonemizer.lock().map_err(|_| poisoned())?;
            phonemizer.write(text, accent, &self.own.list())?
        };
        Ok(Box::new(self.sentence(written, voice, speed)?))
    }

    fn manner(&self, text: &str) -> String {
        self.own.manner(text)
    }

    fn work_at(&self, speed: Speed) -> f64 {
        speed.factor()
    }

    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        let text = crate::speech::kokoro::spelled_plainly(said);
        let written = Written { text, words: Vec::new() };
        let mut spoken = self.sentence(written, voice, Speed::NORMAL)?;
        let piece = spoken.next(Duration::MAX, &Stop::default())?;
        Ok(piece.map_or_else(|| Utterance::nothing(self.sample_rate()), |piece| piece.utterance))
    }
}

/// A sentence, spoken as far as it was asked for.
struct Spoken<'a> {
    phonon: &'a Phonon,
    voice: Voice,
    gain: f32,
    speed: Speed,
    /// As Phonon is given it.
    text: String,
    is_silent: bool,
    /// Their places in the sentence as it was given, and their sounds.
    words: Vec<(Range<usize>, String)>,
    sentence: model::Sentence,
    tries: u64,
    /// All that was made, at the pace that Phonon speaks at.
    sound: Vec<f32>,
    given: Given,
    stretch: Option<Stretch>,
    over: bool,
}

/// How much of a sentence has been handed over: samples of its sound as it was made, samples of what
/// was made of them for the speed, and words.
#[derive(Default)]
struct Given {
    made: usize,
    heard: usize,
    words: usize,
}

impl Speaking for Spoken<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if self.over {
            return Ok(None);
        }
        let rate = self.phonon.sample_rate();
        if self.is_silent {
            self.over = true;
            return Ok(Some(Piece { utterance: Utterance::nothing(rate), rest_ms: None }));
        }
        let begun = Instant::now();
        // Whoever has waited here for another sentence may not be wanted any more: `stop` is looked at
        // after that.
        let _turn = runtime::turn();
        let heard = self.phonon.heard(&self.voice)?;
        let time = patience.mul_f64(SPEAKING);
        let least = (LEAST.as_secs_f64() * self.speed.factor() * f64::from(rate)) as usize;
        loop {
            if stop.is_asked() {
                return Err(SpeechError::Stopped);
            }
            match self.phonon.model.go_on(&mut self.sentence, &heard).map_err(SpeechError::Model)? {
                More::Sound(sound) => self.sound.extend(sound),
                More::End => return Ok(Some(self.end())),
                More::Lost if self.given.made > 0 => return Ok(Some(self.end())),
                More::Lost if self.tries == TRIES => {
                    return Err(SpeechError::Model("the sentence did not come to an end".to_string()));
                }
                More::Lost => {
                    self.sentence =
                        self.phonon.model.begin(&self.text, self.tries).map_err(SpeechError::Model)?;
                    self.tries += 1;
                    self.sound.clear();
                }
            }
            if begun.elapsed() >= time
                && self.sound.len() >= self.given.made + least
                && let Some(piece) = self.so_far()
            {
                return Ok(Some(piece));
            }
        }
    }
}

impl Spoken<'_> {
    /// What can be handed over of a sentence that goes on: up to the last word that is certain to be
    /// over. The sound goes on there without a seam, and if the rest is late nobody hears half a word.
    fn so_far(&mut self) -> Option<Piece> {
        let rate = self.phonon.sample_rate();
        let sounds: Vec<&str> = self.words.iter().map(|(_, sounds)| sounds.as_str()).collect();
        let said = self.phonon.times.so_far(&self.sound, rate, &sounds);
        if said.len() <= self.given.words {
            return None;
        }
        let cut =
            (said.last()?.end_ms as usize * rate as usize / 1000).clamp(self.given.made, self.sound.len());
        if cut == self.given.made {
            return None;
        }
        let words: Vec<(u32, u32)> = said.iter().map(|word| (word.start_ms, word.end_ms)).collect();
        let mut out = self.stretch.as_mut()?.add(&self.sound[self.given.made..cut]);
        // The first piece has the silence that a sentence begins with, and no other has.
        let utterance = self.piece(&mut out, &words, cut);
        let left = self.words.len() - self.given.words;
        let heard_ms = self.given.heard as u64 * 1000 / u64::from(rate);
        let rest_ms = heard_ms * left as u64 / self.given.words.max(1) as u64;
        Some(Piece { utterance, rest_ms: Some(u32::try_from(rest_ms).unwrap_or(u32::MAX)) })
    }

    fn end(&mut self) -> Piece {
        self.over = true;
        let rate = self.phonon.sample_rate();
        let sounds: Vec<&str> = self.words.iter().map(|(_, sounds)| sounds.as_str()).collect();
        let said = self.phonon.times.of(&self.sound, rate, &sounds);
        let words: Vec<(u32, u32)> = said.iter().map(|word| (word.start_ms, word.end_ms)).collect();
        let mut out = Vec::new();
        if let Some(mut stretch) = self.stretch.take() {
            out = stretch.add(&self.sound[self.given.made..]);
            out.extend(stretch.finish());
        }
        let utterance = self.piece(&mut out, &words, self.sound.len());
        Piece { utterance, rest_ms: None }
    }

    /// Makes a piece of the sound that comes next, with those of the words that were not handed over yet.
    /// `words` are the times of all that have been said, at the pace of Phonon.
    fn piece(&mut self, out: &mut Vec<f32>, words: &[(u32, u32)], cut: usize) -> Utterance {
        let rate = self.phonon.sample_rate();
        let is_first = self.given.made == 0;
        let before = self.given.heard as u64 * 1000 / u64::from(rate);
        let length = out.len() as u64 * 1000 / u64::from(rate);
        let at = |ms: u32| {
            let heard = (f64::from(ms) / self.speed.factor()).round() as u64;
            u32::try_from(heard.saturating_sub(before).min(length)).unwrap_or(u32::MAX)
        };
        let new = self.words.iter().zip(words).skip(self.given.words);
        let words = new.map(|((text, _), (start, end))| WordTiming {
            text: text.clone(),
            start_ms: at(*start),
            end_ms: at(*end),
        });
        let mut utterance =
            Utterance { words: words.collect(), samples: std::mem::take(out), ..Utterance::nothing(rate) };
        self.given.words += utterance.words.len();
        self.given.heard += utterance.samples.len();
        self.given.made = cut;
        let silence = |is_end: bool, ms: u32| if is_end { self.speed.shorten(ms) } else { u32::MAX };
        utterance.trim_silence(silence(is_first, pauses::BEFORE_MS), silence(self.over, pauses::AFTER_MS));
        if self.over {
            utterance.fill_quiet_after(self.speed.shorten(pauses::AFTER_MS));
        }
        utterance.louder(self.gain);
        utterance
    }
}

/// The last touches to a sentence that is in words: with the signs that Phonon has learned, and a pause
/// where there is a dash, which it would read over.
fn spoken(text: &str) -> String {
    let mut dashes = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\u{2014}') {
        dashes.push_str(rest[..at].trim_end());
        rest = rest[at + '\u{2014}'.len_utf8()..].trim_start();
        let quotes = ['"', '\'', '\u{201d}', '\u{2019}'];
        let pauses = dashes.trim_end_matches(quotes).ends_with([',', '.', ';', ':', '!', '?', '\u{2026}']);
        let is_inside =
            dashes.ends_with(|sign: char| !sign.is_whitespace()) && rest.contains(char::is_alphanumeric);
        dashes.push_str(if is_inside && !pauses { ", " } else { " " });
    }
    dashes.push_str(rest);
    ptts::preprocess::normalize_text(&dashes, ptts::preprocess::Lang::En, ptts::preprocess::Rules::DEFAULT)
}

fn voice_file(folder: &std::path::Path, voice: &str) -> PathBuf {
    folder.join(format!("{voice}.safetensors"))
}

/// How much louder this voice is to be made, in decibels.
fn gain_of(voice: &str) -> f32 {
    CATALOGUE.iter().find(|(id, ..)| *id == voice).map_or(0.0, |&(.., gain)| gain)
}

fn poisoned() -> SpeechError {
    SpeechError::Phonemes(
        "an earlier sentence ended in a crash, and the dictionaries were left unusable".to_string(),
    )
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    #[test]
    fn the_text_has_the_signs_that_phonon_has_learned_and_a_pause_where_there_is_a_dash() {
        for (text, handed) in [
            ("\u{201c}We\u{2019}ll all come,\u{201d} she said.", "\"We'll all come,\" she said."),
            ("He waited \u{2014} and then left.", "He waited, and then left."),
            ("He waited\u{2014}and then left\u{2014}", "He waited, and then left"),
            ("\u{201c}Wait,\u{201d} \u{2014} he left.", "\"Wait,\" he left."),
            ("Well, \u{2014} yes.", "Well, yes."),
            (
                "The clock (his father's) struck; nobody moved.",
                "The clock, his father's, struck, nobody moved.",
            ),
            ("Oh\u{2026} yes.", "Oh. yes."),
            ("\u{2014}", ""),
        ] {
            assert_eq!(spoken(text).trim(), handed, "{text}");
        }
    }

    /// What Phonon is handed for some hundred sentences, in one number.
    const DIGEST: &str = "dbb787607a2089d8";

    #[test]
    fn another_text_that_is_handed_over_has_another_number() {
        let phonemizer = Phonemizer::new(None, None).unwrap();
        let mut hash = Sha256::new();
        let sentences = include_str!("../../../tests/said_two_ways.txt").lines();
        let sentences = sentences.filter(|line| !line.starts_with(['#', '=']) && !line.is_empty());
        let numbers = [
            "On 14 March 1849 it cost $12,500, or 50% of \u{a3}2.75; the 1980s were \u{2014} well \u{2014} 3.5 times worse.",
            "\u{201c}Dr. Shaw\u{2019}s from St. Louis,\u{201d} said Mr. Hill, \u{201c}isn\u{2019}t he?\u{201d} (Louis XIV.)",
        ];
        let names = include_str!("../kokoro/respelled.txt").lines().filter(|line| !line.starts_with('#'));
        let names = names.filter_map(|line| line.split('\t').next());
        for sentence in sentences.chain(numbers).chain(names) {
            for accent in [Accent::American, Accent::British] {
                hash.update(spoken(&phonemizer.write(&sentence.replace('*', ""), accent, &[]).unwrap().text));
                hash.update("\n");
            }
        }
        let digest = format!("{:x}", hash.finalize());
        assert_eq!(
            &digest[..16],
            DIGEST,
            "Phonon is handed another text than before. Speech that was kept and files that were saved must not \
             be taken for what is said now: give MANNER the next number, unless READING has one already that \
             the last release has not, or this is the first release with Phonon, and put this digest here"
        );
    }

    #[test]
    fn it_is_known_by_what_it_makes_of_a_text() {
        assert_eq!(id(), format!("phonon-31m-en-q8-{MANNER}-read{}", crate::speech::kokoro::READING));
    }
}
