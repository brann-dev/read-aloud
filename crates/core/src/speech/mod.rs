//! A sentence in, audio and the time of every word out.
//!
//! [`SpeechEngine`] is all the rest of the program knows about a speech model. There are two:
//! [`kokoro::Kokoro`] and [`phonon::Phonon`].

mod finish;
mod in_words;
pub mod kokoro;
mod own_words;
pub mod phonon;
mod pieces;
mod speed;
mod stop;
mod stretch;

use std::ops::Range;

use serde::Serialize;

use crate::loudness::{loudness, peak};
use crate::pace::Pace;
use crate::runtime::RuntimeError;

pub use finish::Finish;
pub use in_words::{InWords, Written, reading, spelled};
pub use own_words::{NotAWord, OwnWord, OwnWords};
pub(crate) use pieces::Whole;
pub use pieces::{Piece, Speaking, rest_of_paragraph, speak_among_unless_stopped, speak_unless_stopped};
pub use speed::{NoSuchSpeed, Speed};
pub use stop::Stop;

/// A model that speaks.
pub trait SpeechEngine: Send + Sync {
    /// Names the model and its version, for example `kokoro-82m-v1.0-q8`. Audio made by
    /// one id is never reused for another.
    fn id(&self) -> &str;

    /// Samples per second of the audio it makes.
    fn sample_rate(&self) -> u32;

    /// The voices that can be used now, in the order to offer them.
    fn voices(&self) -> &[Voice];

    /// Speaks one sentence. `voice` is a [`Voice::id`]. A text with nothing to say in it
    /// (only punctuation, say) gives an utterance with no samples, not an error.
    ///
    /// Before and after what is said it is quiet for as long as [`crate::pauses`] has it, whatever
    /// the model leaves there itself: [`Utterance::trim_silence`] sees to that.
    ///
    /// At another speed than normal the voice speaks faster or slower and keeps its pitch,
    /// and its silences are shorter or longer in the same measure. The words' times are those
    /// of the audio that is returned.
    fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError>;

    /// Begins the same sentence, to be handed over in pieces for somebody who waits to hear it.
    /// There is at least one piece. Where there was time for all of it at once, that is what
    /// [`speak`](Self::speak) gives; where there was not, it has a few cuts more.
    ///
    /// An engine that does not know how to do this makes all of it here.
    fn begin<'a>(
        &'a self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        Ok(Box::new(Whole(Some(self.speak(text, voice, speed)?))))
    }

    /// Begins a sentence of a text that is read on. `next` are the sentences that come after it in its
    /// paragraph, in their order. An engine that reads better when it says several in one go makes them
    /// together, and has the next ones there when they are asked for. What it gives is this sentence
    /// alone, as [`begin`](Self::begin) does, and to any other engine it is the same.
    fn begin_among<'a>(
        &'a self,
        text: &str,
        _next: &[&str],
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        self.begin(text, voice, speed)
    }

    /// Does now what would else take long when somebody waits for the first sentence in this voice.
    fn get_ready(&self, _voice: &str, _stop: &Stop) -> Result<(), SpeechError> {
        Ok(())
    }

    /// Whether nothing is being made any more. An engine that says several sentences in one go can still be
    /// at the next ones when the first was handed over.
    fn is_at_rest(&self) -> bool {
        true
    }

    /// How fast it speaks at normal speed, where that is not how long somebody waited for a sentence: the
    /// sentence may have been made already, or something had to be got ready first. `None` for an engine that
    /// makes just what it is asked for.
    fn pace(&self) -> Option<Pace> {
        None
    }

    /// What else than its text, the voice, the speed and the engine's [`id`](Self::id) decides now
    /// how a sentence is said: such words of the person's own as are in it. Audio that was made in
    /// one manner is not used in another. Empty for most sentences.
    fn manner(&self, _text: &str) -> String {
        String::new()
    }

    /// How much work it is to speak a second that is heard at this speed, beside one at normal speed.
    /// It is the same where the work follows the length of what is heard. An engine that knows one pace
    /// only makes two seconds for each that is heard at twice the speed.
    fn work_at(&self, _speed: Speed) -> f64 {
        1.0
    }

    /// Says a word as somebody has spelled it for that, "nih-KOHL", at normal speed. Nothing when
    /// there is nothing to say in it.
    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        self.speak(said, voice, Speed::NORMAL)
    }
}

/// A voice of a speech engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voice {
    /// What the engine calls it, for example `af_heart`.
    pub id: String,
    /// What people see, for example `Heart`.
    pub name: String,
    /// By which of the two dictionaries it says its words.
    pub accent: Accent,
    /// Where somebody comes from who sounds so, if that tells more than the accent does.
    pub origin: Option<Origin>,
    pub speaker: Speaker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    American,
    British,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Ireland,
    Scotland,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    Woman,
    Man,
}

/// One spoken sentence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Utterance {
    /// Mono audio, each sample from -1 to 1.
    #[serde(skip)]
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    /// When each word is spoken, in the order they are spoken.
    pub words: Vec<WordTiming>,
    /// Words that were left out because no pronunciation was found for them.
    pub skipped: Vec<String>,
}

impl Utterance {
    /// One in which nothing is said yet.
    pub fn nothing(sample_rate: u32) -> Self {
        Self { samples: Vec::new(), sample_rate, words: Vec::new(), skipped: Vec::new() }
    }

    /// How long the audio is, in milliseconds.
    pub fn duration_ms(&self) -> u32 {
        samples_to_ms(self.samples.len(), self.sample_rate)
    }

    /// Adds what is said after it. The words' places are taken to be those in one text.
    pub fn append(&mut self, next: Self) {
        let offset_ms = self.duration_ms();
        self.words.extend(next.words.into_iter().map(|word| word.later(offset_ms)));
        self.samples.extend_from_slice(&next.samples);
        self.skipped.extend(next.skipped);
    }

    /// Cuts the silence at both ends down to `keep_before_ms` and `keep_after_ms`, and
    /// moves the words' times with it. An engine pads what it says with silence of its
    /// own choosing; the pause between two sentences is the reader's to choose.
    ///
    /// Audio that is silent throughout is left as it is.
    pub fn trim_silence(&mut self, keep_before_ms: u32, keep_after_ms: u32) {
        let audible = |sample: &f32| sample.abs() >= QUIET;
        let (Some(first), Some(last)) =
            (self.samples.iter().position(audible), self.samples.iter().rposition(audible))
        else {
            return;
        };
        let start = first.saturating_sub(ms_to_samples(keep_before_ms, self.sample_rate));
        let end = (last + 1 + ms_to_samples(keep_after_ms, self.sample_rate)).min(self.samples.len());
        self.samples.truncate(end);
        self.samples.drain(..start);

        let cut_ms = samples_to_ms(start, self.sample_rate);
        let length_ms = self.duration_ms();
        for word in &mut self.words {
            word.start_ms = word.start_ms.saturating_sub(cut_ms).min(length_ms);
            word.end_ms = word.end_ms.saturating_sub(cut_ms).min(length_ms);
        }
    }

    /// Adds what is missing until it is quiet for `ms` at the end, after an engine that stops right
    /// behind the last word. Audio that is silent throughout is left as it is.
    pub fn fill_quiet_after(&mut self, ms: u32) {
        let Some(last) = self.samples.iter().rposition(|sample| sample.abs() >= QUIET) else { return };
        let length = last + 1 + ms_to_samples(ms, self.sample_rate);
        self.samples.resize(length.max(self.samples.len()), 0.0);
    }

    /// Makes it louder by `decibels`, or quieter when that is less than 0, and holds what
    /// would then stand out over [`LOUDEST`] down to it.
    pub fn louder(&mut self, decibels: f32) {
        let factor = 10_f32.powf(decibels / 20.0);
        for sample in &mut self.samples {
            *sample *= factor;
        }
        if peak(&self.samples) > LOUDEST {
            hold_down_peaks(&mut self.samples, ms_to_samples(PEAK_REACH_MS, self.sample_rate));
        }
    }

    /// Makes it `wanted` loud, in the measure of [`loudness`], and says how loud it is then.
    /// That can be less, where most of it would stand out over [`LOUDEST`]. `None`, and
    /// nothing changes, when there is too little sound in it to have a loudness.
    pub fn bring_to(&mut self, wanted: f64) -> Option<f64> {
        let mut now = loudness(&self.samples, self.sample_rate)?;
        // What is held down takes a little off what was asked for: a second and a third turn
        // make up for that.
        for _ in 0..3 {
            self.louder((wanted - now) as f32);
            now = loudness(&self.samples, self.sample_rate)?;
        }
        Some(now)
    }
}

/// Turns the sound down around each peak, `reach` samples before it and after it, and only
/// there. The volume goes down to what the peak needs and comes up again evenly: cutting the
/// peak off would crackle, and turning the whole sentence down for one hard "p" would make
/// it quieter than its neighbours.
fn hold_down_peaks(samples: &mut [f32], reach: usize) {
    // For each sample, the lowest volume that any peak within reach asks for.
    let mut lowest = vec![1.0_f64; samples.len()];
    for (at, sample) in samples.iter().enumerate() {
        let room = f64::from(LOUDEST) / f64::from(sample.abs());
        if room < 1.0 {
            let end = (at + reach + 1).min(lowest.len());
            for volume in &mut lowest[at.saturating_sub(reach)..end] {
                *volume = volume.min(room);
            }
        }
    }
    // The average of those within reach is smooth, and at a peak it is no higher than the
    // peak allows, since everything within reach of it is that low.
    let mut sums = Vec::with_capacity(lowest.len() + 1);
    let mut sum = 0.0;
    sums.push(sum);
    sums.extend(lowest.iter().map(|volume| {
        sum += volume;
        sum
    }));
    for (at, sample) in samples.iter_mut().enumerate() {
        let (start, end) = (at.saturating_sub(reach), (at + reach + 1).min(lowest.len()));
        *sample *= ((sums[end] - sums[start]) / (end - start) as f64) as f32;
    }
}

/// How long before and after a peak the volume is on its way down and up.
const PEAK_REACH_MS: u32 = 5;

/// The largest sample there may be. Full scale is 1, and what the system makes of the sound
/// on its way to the speakers can stand out a little over the samples it is given.
pub const LOUDEST: f32 = 0.95;

/// Below this a sample counts as silence: 40 dB under full volume.
const QUIET: f32 = 0.01;

/// When one word of the text is spoken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WordTiming {
    /// The word's place in the text that was given to [`SpeechEngine::speak`], in bytes.
    pub text: Range<usize>,
    /// Milliseconds from the start of the utterance.
    pub start_ms: u32,
    pub end_ms: u32,
}

impl WordTiming {
    /// The same word, when so much is said before the utterance it is in.
    pub fn later(self, ms: u32) -> Self {
        Self { start_ms: self.start_ms + ms, end_ms: self.end_ms + ms, ..self }
    }
}

/// Why a sentence could not be spoken.
#[derive(Debug, thiserror::Error)]
pub enum SpeechError {
    #[error("there is no voice named {0}")]
    UnknownVoice(String),
    #[error("the voice file {path} is not a voice: {reason}")]
    VoiceFile { path: std::path::PathBuf, reason: String },
    #[error("the speech model at {path} could not be opened: {reason}")]
    ModelFile { path: std::path::PathBuf, reason: String },
    #[error("no voice files were found in {0}")]
    NoVoices(std::path::PathBuf),
    #[error("the text could not be turned into sounds: {0}")]
    Phonemes(String),
    #[error("the speech model failed: {0}")]
    Model(String),
    #[error("it was stopped")]
    Stopped,
    /// It can say nothing at all now, whatever the sentence: another engine has to.
    #[error("{reason}")]
    Unavailable { lacks: Lacks, reason: String },
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
}

/// What an engine needs and does not have now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lacks {
    /// There is no graphics card that it can work on. There may have been one before.
    Card,
    /// There is one, and other programs have too much of its memory.
    CardMemory,
    /// The program that works on the card for it cannot be started, or ends again and again.
    Program,
}

fn ms_to_samples(ms: u32, sample_rate: u32) -> usize {
    usize::try_from(u64::from(ms) * u64::from(sample_rate) / 1000).unwrap_or(usize::MAX)
}

pub(crate) fn samples_to_ms(samples: usize, sample_rate: u32) -> u32 {
    if sample_rate == 0 {
        return 0;
    }
    let ms = (samples as u64).saturating_mul(1000) / u64::from(sample_rate);
    u32::try_from(ms).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1000 samples a second: `quiet` ms of silence, `loud` ms of sound, `quiet` again.
    fn padded(quiet: usize, loud: usize) -> Utterance {
        let mut samples = vec![0.0; quiet];
        samples.extend(std::iter::repeat_n(0.5, loud));
        samples.extend(std::iter::repeat_n(0.001, quiet));
        let word =
            |start: usize, end: usize| WordTiming { text: 0..1, start_ms: start as u32, end_ms: end as u32 };
        Utterance {
            samples,
            sample_rate: 1000,
            words: vec![word(quiet, quiet + loud / 2), word(quiet + loud / 2, quiet + loud)],
            skipped: Vec::new(),
        }
    }

    #[test]
    fn silence_at_the_ends_is_cut_and_the_words_move_with_it() {
        let mut utterance = padded(300, 1000);
        utterance.trim_silence(100, 250);
        assert_eq!(utterance.duration_ms(), 100 + 1000 + 250);
        assert_eq!((utterance.words[0].start_ms, utterance.words[0].end_ms), (100, 600));
        assert_eq!((utterance.words[1].start_ms, utterance.words[1].end_ms), (600, 1100));
    }

    #[test]
    fn what_is_added_is_said_after_it() {
        let mut utterance = padded(300, 1000);
        utterance.skipped.push("Xyzzy".to_string());
        utterance.append(Utterance { skipped: vec!["Qzxwv".to_string()], ..padded(100, 500) });
        assert_eq!(utterance.duration_ms(), 1600 + 700);
        let times: Vec<_> = utterance.words.iter().map(|word| (word.start_ms, word.end_ms)).collect();
        assert_eq!(times, [(300, 800), (800, 1300), (1700, 1950), (1950, 2200)]);
        assert_eq!(utterance.skipped, ["Xyzzy", "Qzxwv"]);
    }

    #[test]
    fn it_never_adds_silence_that_was_not_there() {
        let mut utterance = padded(50, 1000);
        utterance.trim_silence(100, 250);
        assert_eq!(utterance.duration_ms(), 50 + 1000 + 50);
        assert_eq!(utterance.words[0].start_ms, 50);
    }

    #[test]
    fn an_engine_that_stops_short_gets_the_quiet_that_is_left_at_the_end_of_a_sentence() {
        let mut utterance = padded(50, 1000);
        utterance.fill_quiet_after(300);
        assert_eq!(utterance.duration_ms(), 50 + 1000 + 300);
        assert_eq!(utterance.words, padded(50, 1000).words);
        utterance.fill_quiet_after(200);
        assert_eq!(utterance.duration_ms(), 1350, "it only ever adds");
    }

    #[test]
    fn a_gain_makes_every_sample_larger_by_the_same_factor() {
        let mut utterance = padded(10, 10);
        utterance.louder(-6.0206);
        assert!((utterance.samples[15] - 0.25).abs() < 0.0001, "{}", utterance.samples[15]);
        utterance.louder(6.0206);
        assert!((utterance.samples[15] - 0.5).abs() < 0.0001, "{}", utterance.samples[15]);
        assert_eq!(utterance.words, padded(10, 10).words, "it takes no other time");
    }

    /// A second of a tone at half volume, 1000 samples long.
    fn hum() -> Utterance {
        let samples = (0..1000).map(|n| 0.5 * (n as f32 * 0.7).sin()).collect();
        Utterance { samples, sample_rate: 1000, words: Vec::new(), skipped: Vec::new() }
    }

    #[test]
    fn a_peak_is_held_down_and_what_is_not_near_it_stays_as_loud() {
        // An engine may go over full scale by itself, also at the very ends.
        for at in [0, 3, 500, 999] {
            let mut utterance = hum();
            utterance.samples[at] = -1.6;
            let before = utterance.samples.clone();
            utterance.louder(0.0);
            assert!((peak(&utterance.samples) - LOUDEST).abs() < 0.0001, "{}", peak(&utterance.samples));
            for (n, (after, before)) in utterance.samples.iter().zip(&before).enumerate() {
                // 5 ms on its way down, and what is averaged reaches 5 ms further.
                if n.abs_diff(at) > 10 {
                    assert!((after - before).abs() < 0.0001, "sample {n} of a peak at {at}");
                }
                assert!(after.abs() <= before.abs(), "sample {n} of a peak at {at}");
            }
        }
    }

    #[test]
    fn nothing_goes_over_however_loud_it_is_made() {
        for decibels in [0.0, 3.0, 12.0, 40.0] {
            let mut utterance = hum();
            utterance.samples[200] = 0.9;
            utterance.samples[204] = -1.2;
            utterance.louder(decibels);
            assert!(peak(&utterance.samples) <= LOUDEST + 0.0001, "{decibels} dB");
        }
        let mut nothing = padded(0, 0);
        nothing.louder(6.0);
        assert!(nothing.samples.is_empty());
    }

    #[test]
    fn it_is_brought_to_a_loudness_also_where_peaks_are_held_down() {
        let tone =
            |loudest: f32| -> Vec<f32> { (0..48_000).map(|n| loudest * (n as f32 * 0.26).sin()).collect() };
        for (loudest, wanted) in [(0.9, -21.0), (0.01, -21.0), (0.05, -9.0)] {
            let mut utterance = Utterance { samples: tone(loudest), sample_rate: 24_000, ..hum() };
            for peak in utterance.samples.iter_mut().step_by(4000) {
                *peak = loudest * 4.0;
            }
            let reached = utterance.bring_to(wanted).expect("there is sound in it");
            assert!((reached - wanted).abs() < 0.05, "{reached} and not {wanted}");
            assert!(peak(&utterance.samples) <= LOUDEST + 0.0001);
        }
        let mut silent = padded(0, 100);
        assert_eq!(silent.bring_to(-21.0), None);
        assert_eq!(silent, padded(0, 100), "a tenth of a second has no loudness");
    }

    #[test]
    fn audio_that_is_silent_throughout_is_left_alone() {
        let mut utterance =
            Utterance { samples: vec![0.0; 500], sample_rate: 1000, words: Vec::new(), skipped: Vec::new() };
        utterance.trim_silence(100, 100);
        assert_eq!(utterance.duration_ms(), 500);
    }

    #[test]
    fn a_word_timed_inside_the_cut_silence_stays_inside_the_audio() {
        let mut utterance = padded(300, 1000);
        utterance.words[0].start_ms = 20;
        utterance.words[1].end_ms = 1590;
        utterance.trim_silence(100, 100);
        assert_eq!(utterance.words[0].start_ms, 0);
        assert_eq!(utterance.words[1].end_ms, utterance.duration_ms());
    }
}
