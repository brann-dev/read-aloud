//! Kokoro-82M, run through ONNX Runtime.
//!
//! The model file is the export that also returns how long each sound lasts
//! (`onnx-community/Kokoro-82M-v1.0-ONNX-timestamped`), which is what the word timings
//! are made from.

mod fallback;
mod phonemes;
mod timing;
mod voices;

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use misaki_rs::Fallback;
use ort::session::{RunOptions, Session};
use ort::value::Tensor;

use self::phonemes::{Phonemized, Phonemizer};
use self::voices::{STYLE_WIDTH, VoicePack};
use crate::runtime::OnnxRuntime;
use crate::speech::{Accent, Speaker, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice, WordTiming};

/// The silence kept around a sentence, and where a long sentence was spoken in two parts.
/// Two sentences in a row are then 0.4 s apart. These are at normal speed.
const SILENCE_BEFORE_MS: u32 = 100;
const SILENCE_AFTER_MS: u32 = 300;
const SILENCE_INSIDE_MS: u32 = 200;

const SAMPLE_RATE: u32 = 24_000;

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

pub struct Kokoro {
    id: String,
    session: Mutex<Session>,
    phonemizer: Mutex<Phonemizer>,
    voices: Vec<Voice>,
    packs: HashMap<String, VoicePack>,
}

impl Kokoro {
    /// Opens the model and every catalogue voice found in the voices folder.
    /// `threads` is how many processor threads one sentence may use.
    pub fn load(
        files: &KokoroFiles,
        runtime: &OnnxRuntime,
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

        Ok(Self {
            id: id(&files.model),
            session: Mutex::new(session),
            phonemizer: Mutex::new(Phonemizer::new(fallbacks.american, fallbacks.british)?),
            voices,
            packs,
        })
    }

    /// How many threads to give one sentence on this computer: as many as it runs at
    /// once, four at most. More threads than that halves the speed; on two cores that
    /// each run two threads, four is as fast as two (docs/results/speech-engines.md).
    pub fn sensible_threads() -> usize {
        std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 4)
    }

    /// The audio, and how many frames of it each token has, the padding token at each end
    /// included. A stop ends it between two steps of the model.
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
        let speed = Tensor::from_array(([1], vec![speed.factor() as f32])).map_err(failed)?;

        let options = Arc::new(RunOptions::new().map_err(failed)?);
        let ending = options.clone();
        // If it cannot be ended, it goes on to its end.
        let end = move || drop(ending.terminate());
        let mut session = self.session.lock().map_err(|_| poisoned())?;
        let inputs = ort::inputs!["input_ids" => input_ids, "style" => style, "speed" => speed];
        let outputs = stop
            .during(end, || session.run_with_options(inputs, &*options))
            .ok_or(SpeechError::Stopped)?
            .map_err(|error| if stop.is_asked() { SpeechError::Stopped } else { failed(error) })?;
        let (_, waveform) = outputs["waveform"].try_extract_tensor::<f32>().map_err(failed)?;
        let (_, durations) = outputs["durations"].try_extract_tensor::<f32>().map_err(failed)?;
        Ok((waveform.to_vec(), durations.iter().copied().map(timing::frames).collect()))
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
        self.speak_until(text, voice, speed, &Stop::default())
    }

    fn speak_until(
        &self,
        text: &str,
        voice: &str,
        speed: Speed,
        stop: &Stop,
    ) -> Result<Utterance, SpeechError> {
        let unknown = || SpeechError::UnknownVoice(voice.to_string());
        let pack = self.packs.get(voice).ok_or_else(unknown)?;
        let accent = self.voices.iter().find(|known| known.id == voice).ok_or_else(unknown)?.accent;
        let spoken: Phonemized = {
            let phonemizer = self.phonemizer.lock().map_err(|_| poisoned())?;
            phonemizer.phonemize(text, accent)?
        };

        let mut utterance = Utterance {
            samples: Vec::new(),
            sample_rate: SAMPLE_RATE,
            words: Vec::with_capacity(spoken.words.len()),
            skipped: spoken.skipped.clone(),
        };
        let pieces = phonemes::pieces(&spoken);
        for (number, piece) in pieces.iter().enumerate() {
            let tokens = &spoken.tokens[piece.clone()];
            let (samples, durations) = self.run(tokens, pack.style(tokens.len()), speed, stop)?;
            let words: Vec<_> = spoken.words.iter().filter(|word| inside(&word.tokens, piece)).collect();
            let spans: Vec<Range<usize>> = words
                .iter()
                .map(|word| word.tokens.start - piece.start..word.tokens.end - piece.start)
                .collect();
            let times = timing::word_times(&durations, samples.len(), SAMPLE_RATE, &spans);
            let mut part = Utterance {
                samples,
                sample_rate: SAMPLE_RATE,
                words: (words.iter().zip(times))
                    .map(|(word, (start_ms, end_ms))| WordTiming {
                        text: word.text.clone(),
                        start_ms,
                        end_ms,
                    })
                    .collect(),
                skipped: Vec::new(),
            };
            // Kokoro puts about 0.3 s of silence before what it says and 0.5 s after.
            // Where a long sentence was cut in two, that would be a pause nobody wrote.
            let before = if number == 0 { SILENCE_BEFORE_MS } else { SILENCE_INSIDE_MS / 2 };
            let after = if number + 1 == pieces.len() { SILENCE_AFTER_MS } else { SILENCE_INSIDE_MS / 2 };
            part.trim_silence(speed.shorten(before), speed.shorten(after));

            let offset_ms = utterance.duration_ms();
            utterance.words.extend(part.words.into_iter().map(|word| WordTiming {
                start_ms: offset_ms + word.start_ms,
                end_ms: offset_ms + word.end_ms,
                ..word
            }));
            utterance.samples.extend_from_slice(&part.samples);
        }
        // Last, and here, so that the reading, the samples and a file all sound the same.
        utterance.louder(gain_of(voice));
        Ok(utterance)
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
    format!("kokoro-82m-v1.0-{}", model_kind(model))
}

/// `q8` for the 8-bit model file, `f32` for the full one: part of the engine's id, since
/// the two do not make the same audio.
fn model_kind(model: &Path) -> &'static str {
    let name = model.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    if name.contains("quantized") || name.contains("q8") { "q8" } else { "f32" }
}
