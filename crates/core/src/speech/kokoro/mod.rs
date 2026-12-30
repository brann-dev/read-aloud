//! Kokoro-82M, run through ONNX Runtime.
//!
//! The model file is the export that also returns how long each sound lasts
//! (`onnx-community/Kokoro-82M-v1.0-ONNX-timestamped`), which is what the word timings
//! are made from.

mod corrections;
mod fallback;
mod pace;
pub(crate) mod phonemes;
mod prepared;
mod respelled;
mod short;
mod spelled;
mod timing;
mod two_ways;
mod voices;
mod written_out;

pub(crate) use spelled::plainly as spelled_plainly;

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use misaki_rs::Fallback;
use ort::session::{RunOptions, Session};
use ort::value::Tensor;

use self::pace::Pace;
use self::phonemes::{BreakKind, Phonemized, Phonemizer, Room};
use self::voices::{STYLE_WIDTH, VoicePack};
use crate::runtime::{self, OnnxRuntime};
use crate::speech::{
    Accent, OwnWord, OwnWords, Piece, Speaker, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance,
    Voice, WordTiming, speak_unless_stopped,
};

/// The silence kept around a sentence, at normal speed. What more there is between two is not the
/// engine's to say.
const SILENCE_BEFORE_MS: u32 = crate::pauses::BEFORE_MS;
const SILENCE_AFTER_MS: u32 = crate::pauses::AFTER_MS;
/// The silence where a sentence was cut at a comma or the like: as long as Kokoro itself is
/// quiet there in a sentence that is not cut (docs/results/speech-engines.md).
const SILENCE_AT_PAUSE_MS: u32 = 400;
/// And where it was cut between two words: a breath.
const SILENCE_INSIDE_MS: u32 = 200;

const SAMPLE_RATE: u32 = 24_000;

/// Another number whenever a text is turned into other sounds than before, by a rule or by a word in
/// `corrections.txt`. It is part of the engine's id: speech that is kept, and files that were saved,
/// are not taken for what would be spoken now. A test in `two_ways` notices when it is forgotten.
pub(crate) const READING: u32 = 2;

/// The English voices of Kokoro v1.0 that the app offers, best first by their maker's own
/// grades. A voice is offered when its file is in the voices folder.
///
/// The last column makes them equally loud: the decibels that bring each voice to -21 LUFS,
/// which is about where the twelve were on average. By themselves they are up to 6 dB apart
/// (docs/results/speech-engines.md has how to measure them).
const CATALOGUE: &[(&str, &str, Accent, Speaker, f32)] = &[
    ("af_heart", "Heart", Accent::American, Speaker::Woman, 1.6),
    ("bf_emma", "Emma", Accent::British, Speaker::Woman, -0.6),
    ("am_michael", "Michael", Accent::American, Speaker::Man, 3.2),
    ("af_bella", "Bella", Accent::American, Speaker::Woman, 0.3),
    ("bm_george", "George", Accent::British, Speaker::Man, 0.7),
    ("af_nicole", "Nicole", Accent::American, Speaker::Woman, 0.7),
    ("am_fenrir", "Fenrir", Accent::American, Speaker::Man, -1.5),
    ("bf_isabella", "Isabella", Accent::British, Speaker::Woman, -3.1),
    ("am_puck", "Puck", Accent::American, Speaker::Man, -2.0),
    ("bm_fable", "Fable", Accent::British, Speaker::Man, 1.4),
    ("af_sarah", "Sarah", Accent::American, Speaker::Woman, 0.0),
    ("bm_lewis", "Lewis", Accent::British, Speaker::Man, 2.6),
];

/// The voices in the catalogue, in the order they are offered: also before any of them has
/// been downloaded.
pub fn catalogue() -> impl Iterator<Item = Voice> {
    CATALOGUE.iter().map(|&(id, name, accent, speaker, _)| Voice {
        id: id.to_string(),
        name: name.to_string(),
        accent,
        origin: None,
        speaker,
    })
}

/// How much louder this voice is to be made, in decibels.
fn gain_of(voice: &str) -> f32 {
    CATALOGUE.iter().find(|(id, ..)| *id == voice).map_or(0.0, |&(.., gain)| gain)
}

/// Where Kokoro's files are.
#[derive(Debug, Clone)]
pub struct KokoroFiles {
    /// The model: an ONNX file with the outputs `waveform` and `durations`.
    pub model: PathBuf,
    /// A folder of voice files named `ID.bin`.
    pub voices: PathBuf,
}

/// Pronunciations for the words the dictionaries lack, one maker per accent.
#[derive(Default)]
pub struct Fallbacks {
    pub american: Option<Box<dyn Fallback>>,
    pub british: Option<Box<dyn Fallback>>,
}

/// How words are said, for whoever looks into that: no voice is needed for it.
pub struct Sounds(Phonemizer);

impl Sounds {
    pub fn new(fallbacks: Fallbacks) -> Result<Self, SpeechError> {
        Phonemizer::new(fallbacks.american, fallbacks.british).map(Self)
    }

    /// Each word of a text that is spoken, by its place there, and its sounds.
    pub fn of(
        &self,
        text: &str,
        accent: Accent,
        own: &[OwnWord],
    ) -> Result<Vec<(Range<usize>, String)>, SpeechError> {
        let spoken = self.0.phonemize(text, accent, own)?;
        Ok(spoken
            .words
            .into_iter()
            .map(|word| (word.text, self.0.written(&spoken.tokens[word.tokens])))
            .collect())
    }
}

pub struct Kokoro {
    id: String,
    session: Mutex<Session>,
    phonemizer: Mutex<Phonemizer>,
    voices: Vec<Voice>,
    packs: HashMap<String, VoicePack>,
    pace: Mutex<Pace>,
    own: Arc<OwnWords>,
}

/// A sentence with the time of each of its sounds ([`Kokoro::speak_with_sounds`]).
pub struct WithSounds {
    /// Its own words are left empty.
    pub utterance: Utterance,
    /// Each with its start and end, in milliseconds.
    pub sounds: Vec<(char, (u32, u32))>,
    /// Their places in the text, and which of the sounds are theirs.
    pub words: Vec<(Range<usize>, Range<usize>)>,
}

/// Said to nobody when the voices are opened, to find out how fast this computer is before
/// somebody waits for a sentence. It is short: on a slow one it takes most of a second.
const TRIAL: &str = "One, two, three.";

impl Kokoro {
    /// Opens the model and every catalogue voice found in the voices folder.
    /// `threads` is how many processor threads one sentence may use.
    pub fn load(
        files: &KokoroFiles,
        runtime: &'static OnnxRuntime,
        fallbacks: Fallbacks,
        threads: usize,
    ) -> Result<Self, SpeechError> {
        let model_error = |reason: String| SpeechError::ModelFile { path: files.model.clone(), reason };
        if !files.model.is_file() {
            return Err(model_error("the file is not there".to_string()));
        }
        let session = Session::builder(runtime.environment())
            .and_then(|builder| builder.with_intra_threads(threads.max(1)).map_err(Into::into))
            .and_then(|mut builder| builder.commit_from_file(&files.model))
            .map_err(|error| model_error(error.to_string()))?;
        for output in ["waveform", "durations"] {
            if !session.outputs().iter().any(|known| known.name() == output) {
                return Err(model_error(format!("it has no output named {output}")));
            }
        }

        let mut voices = Vec::new();
        let mut packs = HashMap::new();
        for voice in catalogue() {
            let path = files.voices.join(format!("{}.bin", voice.id));
            if path.is_file() {
                packs.insert(voice.id.clone(), VoicePack::read(&path)?);
                voices.push(voice);
            }
        }
        if voices.is_empty() {
            return Err(SpeechError::NoVoices(files.voices.clone()));
        }

        let kokoro = Self {
            id: id(&files.model),
            session: Mutex::new(session),
            phonemizer: Mutex::new(Phonemizer::new(fallbacks.american, fallbacks.british)?),
            voices,
            packs,
            pace: Mutex::new(Pace::default()),
            own: Arc::default(),
        };
        kokoro.speak(TRIAL, &kokoro.voices[0].id, Speed::NORMAL)?;
        Ok(kokoro)
    }

    /// From now on it says the words of this list as the list has it, whatever is put into it.
    #[must_use]
    pub fn with_own_words(self, own: Arc<OwnWords>) -> Self {
        Self { own, ..self }
    }

    /// Speaks a sentence and tells when each of its sounds is said, for whoever teaches or measures
    /// what finds words in speech (`crates/word-times`). A sound is one of the letters that
    /// [`Sounds`] writes, a mark or a space; the words are ranges of the sounds.
    pub fn speak_with_sounds(
        &self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<WithSounds, SpeechError> {
        let sounds = |phonemizer: &Phonemizer, accent: Accent| phonemizer.phonemize(text, accent, &[]);
        let sentence = self.sentence(voice, speed, sounds)?;
        let tokens = &sentence.sounds.tokens;
        let (samples, durations) =
            self.run(tokens, sentence.pack.style(tokens.len()), speed, &Stop::default())?;
        let each: Vec<Range<usize>> = (0..tokens.len()).map(|at| at..at + 1).collect();
        let times = timing::word_times(&durations, samples.len(), SAMPLE_RATE, &each);
        let timed = |(text, (start_ms, end_ms))| WordTiming { text, start_ms, end_ms };
        let mut utterance = Utterance {
            samples,
            sample_rate: SAMPLE_RATE,
            words: each.into_iter().zip(times).map(timed).collect(),
            skipped: Vec::new(),
        };
        utterance.trim_silence(speed.shorten(SILENCE_BEFORE_MS), speed.shorten(SILENCE_AFTER_MS));
        utterance.louder(sentence.gain);
        let written = self.phonemizer.lock().map_err(|_| poisoned())?.written(tokens);
        let times = std::mem::take(&mut utterance.words).into_iter();
        Ok(WithSounds {
            sounds: written.chars().zip(times.map(|time| (time.start_ms, time.end_ms))).collect(),
            words: sentence
                .sounds
                .words
                .iter()
                .map(|word| (word.text.clone(), word.tokens.clone()))
                .collect(),
            utterance,
        })
    }

    /// The audio, and how many frames of it each token has, the padding token at each end
    /// included.
    fn run(
        &self,
        tokens: &[i64],
        style: &[f32],
        speed: Speed,
        stop: &Stop,
    ) -> Result<(Vec<f32>, Vec<f32>), SpeechError> {
        let failed = |error: ort::Error| SpeechError::Model(error.to_string());
        let mut padded = Vec::with_capacity(tokens.len() + 2);
        padded.push(0);
        padded.extend_from_slice(tokens);
        padded.push(0);
        let input_ids = Tensor::from_array(([1, padded.len()], padded)).map_err(failed)?;
        let style = Tensor::from_array(([1, STYLE_WIDTH], style.to_vec())).map_err(failed)?;
        let factor = Tensor::from_array(([1], vec![speed.factor() as f32])).map_err(failed)?;
        let inputs = ort::inputs!["input_ids" => input_ids, "style" => style, "speed" => factor];

        // The model stops between two of its steps, which are some milliseconds each.
        let options = Arc::new(RunOptions::new().map_err(failed)?);
        let running = options.clone();
        let interrupt = move || {
            // If it cannot be stopped, it ends by itself.
            let _ = running.terminate();
        };

        // Whoever has waited here for another sentence may not be wanted any more: `stop` is
        // looked at after that.
        let _turn = runtime::turn();
        let mut session = self.session.lock().map_err(|_| poisoned())?;
        let started = Instant::now();
        let outputs = match stop.during(interrupt, || session.run_with_options(inputs, &options)) {
            Some(Ok(outputs)) => outputs,
            Some(Err(error)) if !stop.is_asked() => return Err(failed(error)),
            Some(Err(_)) | None => return Err(SpeechError::Stopped),
        };
        self.pace().note(tokens.len(), speed, started.elapsed());
        let (_, waveform) = outputs["waveform"].try_extract_tensor::<f32>().map_err(failed)?;
        let (_, durations) = outputs["durations"].try_extract_tensor::<f32>().map_err(failed)?;
        Ok((waveform.to_vec(), durations.iter().copied().map(timing::frames).collect()))
    }

    fn pace(&self) -> MutexGuard<'_, Pace> {
        self.pace.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// As much as can be made in this time, and in two fifths more. When nothing of a sentence
    /// has been heard, a longer wait is better than a wait in the middle of it: its first piece
    /// is long enough for the next one to be made meanwhile, which may be one that is not cut.
    fn room(&self, patience: Duration, speed: Speed, is_first: bool) -> Room {
        let pace = self.pace();
        let longer = patience.saturating_add(patience / 5 * 2);
        let (well, at_most) = (pace.sounds_in(patience, speed), pace.sounds_in(longer, speed));
        let least = if is_first { pace.heard_while_making(phonemes::UNCUT) } else { 0 };
        Room { least, well, at_most: at_most.max(least / 2 * 3) }
    }

    /// `sounds` is asked for what is to be said in the voice's accent.
    fn sentence(
        &self,
        voice: &str,
        speed: Speed,
        sounds: impl FnOnce(&Phonemizer, Accent) -> Result<Phonemized, SpeechError>,
    ) -> Result<Sentence<'_>, SpeechError> {
        let unknown = || SpeechError::UnknownVoice(voice.to_string());
        let pack = self.packs.get(voice).ok_or_else(unknown)?;
        let accent = self.voices.iter().find(|known| known.id == voice).ok_or_else(unknown)?.accent;
        let sounds = {
            let phonemizer = self.phonemizer.lock().map_err(|_| poisoned())?;
            sounds(&phonemizer, accent)?
        };
        Ok(Sentence {
            kokoro: self,
            pack,
            gain: gain_of(voice),
            speed,
            sounds,
            made: 0,
            made_ms: 0,
            over: false,
        })
    }
}

impl SpeechEngine for Kokoro {
    fn id(&self) -> &str {
        &self.id
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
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
        let own = self.own.list();
        let sounds = |phonemizer: &Phonemizer, accent: Accent| phonemizer.phonemize(text, accent, &own);
        Ok(Box::new(self.sentence(voice, speed, sounds)?))
    }

    fn manner(&self, text: &str) -> String {
        self.own.manner(text)
    }

    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        let sounds = |phonemizer: &Phonemizer, accent: Accent| Ok(phonemizer.phonemize_spelled(said, accent));
        let mut sentence = self.sentence(voice, Speed::NORMAL, sounds)?;
        let piece = sentence.next(Duration::MAX, &Stop::default())?;
        Ok(piece.map_or_else(|| Utterance::nothing(SAMPLE_RATE), |piece| piece.utterance))
    }
}

/// A sentence, spoken as far as it was asked for.
struct Sentence<'a> {
    kokoro: &'a Kokoro,
    pack: &'a VoicePack,
    gain: f32,
    speed: Speed,
    sounds: Phonemized,
    /// How many of its sounds have been spoken, and how long that took to say.
    made: usize,
    made_ms: u32,
    over: bool,
}

impl Speaking for Sentence<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if self.over {
            return Ok(None);
        }
        let all = self.sounds.tokens.len();
        let is_first = self.made == 0;
        let room = self.kokoro.room(patience, self.speed, is_first);
        let sounds = phonemes::next_piece(&self.sounds, self.made, room);
        let is_last = sounds.end == all;
        let mut utterance =
            if sounds.is_empty() { Utterance::nothing(SAMPLE_RATE) } else { self.say(&sounds, stop)? };
        // Kokoro puts about 0.3 s of silence before what it says and 0.5 s after. Where a
        // sentence was cut in two, that would be a pause nobody wrote.
        let before = if is_first { SILENCE_BEFORE_MS } else { self.silence_at(sounds.start) / 2 };
        let after = if is_last { SILENCE_AFTER_MS } else { self.silence_at(sounds.end) / 2 };
        utterance.trim_silence(self.speed.shorten(before), self.speed.shorten(after));
        // Here, so that the reading, the samples and a file all sound the same.
        utterance.louder(self.gain);
        if is_first {
            utterance.skipped = std::mem::take(&mut self.sounds.skipped);
        }

        self.made = sounds.end;
        self.made_ms = self.made_ms.saturating_add(utterance.duration_ms());
        self.over = is_last;
        // As fast as it was so far.
        let rest_ms = u64::from(self.made_ms) * (all - self.made) as u64 / self.made.max(1) as u64;
        let rest_ms = (!is_last).then(|| u32::try_from(rest_ms).unwrap_or(u32::MAX));
        Ok(Some(Piece { utterance, rest_ms }))
    }
}

impl Sentence<'_> {
    /// How long the voice is quiet at this cut.
    fn silence_at(&self, cut: usize) -> u32 {
        let pauses = |known: &phonemes::Break| known.at == cut && known.kind == BreakKind::Pause;
        if self.sounds.breaks.iter().any(pauses) { SILENCE_AT_PAUSE_MS } else { SILENCE_INSIDE_MS }
    }

    /// These sounds as Kokoro says them, with its own silence around them.
    fn say(&self, sounds: &Range<usize>, stop: &Stop) -> Result<Utterance, SpeechError> {
        let tokens = &self.sounds.tokens[sounds.clone()];
        let (samples, durations) =
            self.kokoro.run(tokens, self.pack.style(tokens.len()), self.speed, stop)?;
        let words: Vec<_> = self.sounds.words.iter().filter(|word| inside(&word.tokens, sounds)).collect();
        let spans: Vec<Range<usize>> = words
            .iter()
            .map(|word| word.tokens.start - sounds.start..word.tokens.end - sounds.start)
            .collect();
        let times = timing::word_times(&durations, samples.len(), SAMPLE_RATE, &spans);
        Ok(Utterance {
            samples,
            sample_rate: SAMPLE_RATE,
            words: (words.iter().zip(times))
                .map(|(word, (start_ms, end_ms))| WordTiming { text: word.text.clone(), start_ms, end_ms })
                .collect(),
            skipped: Vec::new(),
        })
    }
}

fn inside(word: &Range<usize>, piece: &Range<usize>) -> bool {
    word.start >= piece.start && word.end <= piece.end
}

fn poisoned() -> SpeechError {
    SpeechError::Model("an earlier sentence ended in a crash, and the model was left unusable".to_string())
}

/// What the engine with this model calls itself: to be known before it has been opened too.
pub fn id(model: &Path) -> String {
    format!("kokoro-82m-v1.0-{}-read{READING}", model_kind(model))
}

/// `q8` for the 8-bit model file, `f32` for the full one: part of the engine's id, since
/// the two do not make the same audio.
fn model_kind(model: &Path) -> &'static str {
    let name = model.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    if name.contains("quantized") || name.contains("q8") { "q8" } else { "f32" }
}
