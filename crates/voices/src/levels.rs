//! The sets of voices that need a graphics card, as levels like the others, and the list of all of them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use readaloud_core::levels::{self, Cost, Given, Level, Needs, STORYTELLER};
use readaloud_core::models::Asset;
use readaloud_core::speech::Accent::{American, British};
use readaloud_core::speech::Origin::{Ireland, Scotland};
use readaloud_core::speech::Speaker::{Man, Woman};
use readaloud_core::speech::{self, Accent, Origin, SpeechEngine, reading};
use readaloud_core::wav;

use crate::files::{self, KnownFile};
use crate::{Neighbours, OnCard, OneVoice, Program, REST_AFTER, SAMPLE_RATE, Set, VoiceSource};

/// Ming 3.0 TTS, with the voices that its makers gave it.
pub const MING: &str = "ming";
/// Qwen3-TTS, with voices that were made for this app.
pub const QWEN: &str = "qwen";

/// Another number whenever something else is made of the same text than before, but for what the rules for
/// how words are said make of it, which have a number of their own ([`reading`]). It is part of the engine's
/// id, by which speech that is kept is known.
const MANNER: u32 = 1;

/// Where the program is that works on the card, and what it needs.
#[derive(Debug, Clone)]
pub struct Parts {
    pub helper: PathBuf,
    pub library: PathBuf,
    /// As in [`Program::driver_cache`]. It is also noted there which voices have been on the card before.
    pub drivers: Option<PathBuf>,
}

impl Parts {
    /// The program beside the one that runs, and its library in the folder that is named. While working on the
    /// app they are elsewhere, and named by READALOUD_VOICES_HELPER and READALOUD_VOICES_LIBRARY.
    pub fn beside(running: &Path, library: PathBuf, drivers: Option<PathBuf>) -> Self {
        let named = |by: &str| std::env::var_os(by).map(PathBuf::from);
        let name = format!("read-aloud-voices{}", std::env::consts::EXE_SUFFIX);
        Self {
            helper: named("READALOUD_VOICES_HELPER").unwrap_or_else(|| running.with_file_name(name)),
            library: named("READALOUD_VOICES_LIBRARY").unwrap_or(library),
            drivers,
        }
    }
}

/// Everything that can speak, in the order to offer it.
pub fn all(parts: &Parts) -> Vec<Level> {
    let mut all = levels::all();
    let after = all.iter().position(|level| level.id == STORYTELLER).map_or(all.len(), |at| at + 1);
    all.splice(after..after, on_a_card(parts));
    all
}

/// The name of the folder that the voice file goes into, and the first part of the engine's id.
const MING_NAME: &str = "ming-3.0-tts-0.5b";
const QWEN_NAME: &str = "qwen3-tts-1.7b";

fn on_a_card(parts: &Parts) -> [Level; 2] {
    let both = &Neighbours::default();
    [
        level(MING, MING_NAME, files::ming(), mings(), (parts, both)),
        level(QWEN, QWEN_NAME, files::qwen_large(), qwens(), (parts, both)),
    ]
}

/// The set of one of the two levels, and the folder of its voice file. For whoever measures it.
pub fn set(id: &str) -> Option<(Set, &'static str)> {
    match id {
        MING => Some((of_file(MING_NAME, &files::ming(), mings()), MING_NAME)),
        QWEN => Some((of_file(QWEN_NAME, &files::qwen_large(), qwens()), QWEN_NAME)),
        _ => None,
    }
}

fn of_file(name: &str, file: &KnownFile, voices: Vec<OneVoice>) -> Set {
    Set {
        id: format!("{name}-q8-{MANNER}-read{}", reading()),
        engine: file.engine,
        file: file.asset.file.clone(),
        memory_mb: file.card_mb,
        voices,
    }
}

fn level(
    id: &'static str,
    name: &'static str,
    file: KnownFile,
    voices: Vec<OneVoice>,
    (parts, neighbours): (&Parts, &Neighbours),
) -> Level {
    let set = of_file(name, &file, voices);
    let (asset, parts, neighbours) = (file.asset, parts.clone(), neighbours.clone());
    Level {
        id,
        engine: set.id.clone(),
        assets: vec![Asset { file: format!("{name}/{}", asset.file), ..asset }],
        voices: set.voices.iter().map(|one| one.voice.clone()).collect(),
        tells_words: true,
        needs: Needs::Card { memory_mb: file.card_mb },
        // It speaks at one pace, and what is heard at twice that is half of what was made.
        cost: Cost { beside_standard: 1.0, at_double: 2.0 },
        open: Arc::new(move |given: &Given<'_>| {
            let program = Program {
                helper: parts.helper.clone(),
                library: parts.library.clone(),
                voices: given.files.join(name),
                // Two helpers that run at the same time do not share one: NVIDIA's driver writes what the second
                // of them adds where it does not look for it later, and the next start is as slow as the first.
                driver_cache: parts.drivers.as_ref().map(|drivers| drivers.join(name)),
            };
            let (own, news) = (given.own_words.clone(), given.news.clone());
            let opened = OnCard::new(set.clone(), program, own, news, &neighbours, REST_AFTER)?;
            Ok(Arc::new(opened) as Arc<dyn SpeechEngine>)
        }),
    }
}

fn voice(
    (id, name): (&str, &str),
    accent: Accent,
    origin: Option<Origin>,
    speaker: speech::Speaker,
    gain: f32,
    from: VoiceSource,
) -> OneVoice {
    let voice = speech::Voice { id: id.to_string(), name: name.to_string(), accent, origin, speaker };
    OneVoice { voice, from, gain }
}

/// The voices that are in Ming's file, by the names that they have there, in the order to offer them.
///
/// The last column makes them equally loud: the decibels that bring each to -21 LUFS, as with the others.
fn mings() -> Vec<OneVoice> {
    let of = |id, name, accent, speaker, gain, built_in: &str| {
        voice((id, name), accent, None, speaker, gain, VoiceSource::BuiltIn(built_in.to_string()))
    };
    vec![
        of("mg_george", "George", British, Man, 3.2, "UK_George"),
        of("mg_emma", "Emma", American, Woman, 2.8, "US_Emma"),
        of("mg_charlotte", "Charlotte", British, Woman, 3.5, "UK_Charlotte"),
        of("mg_james", "James", American, Man, 5.3, "US_James"),
    ]
}

/// The recording of a voice and its words, from `data/voices`. Whose they are is in `data/voices/README.md`.
macro_rules! recording {
    ($name:literal) => {
        (
            include_bytes!(concat!("../data/voices/", $name, ".wav")).as_slice(),
            include_str!(concat!("../data/voices/", $name, ".txt")),
        )
    };
}

/// Nobody's voices: each was made from a description, and Qwen speaks like its recording. In the order to
/// offer them, with the same last column.
fn qwens() -> Vec<OneVoice> {
    let of = |id, name, accent, origin, speaker, gain, (sound, words): (&[u8], &str)| {
        // A recording that cannot be read is found by a test, and the helper would say so.
        let sound = wav::from_bytes(sound).ok().filter(|sound| sound.sample_rate == SAMPLE_RATE);
        let samples = sound.map_or_else(Vec::new, |sound| sound.samples);
        let from = VoiceSource::Recording { samples, words: words.trim().to_string() };
        voice((id, name), accent, origin, speaker, gain, from)
    };
    vec![
        of("qw_arthur", "Arthur", British, None, Man, -0.4, recording!("arthur")),
        of("qw_laurel", "Laurel", American, None, Woman, 1.8, recording!("laurel")),
        of("qw_tom", "Tom", British, None, Man, 2.7, recording!("tom")),
        of("qw_nora", "Nora", British, Some(Ireland), Woman, 3.2, recording!("nora")),
        of("qw_beatrice", "Beatrice", British, None, Woman, -1.5, recording!("beatrice")),
        of("qw_angus", "Angus", British, Some(Scotland), Man, 7.3, recording!("angus")),
        of("qw_maeve", "Maeve", British, Some(Ireland), Woman, 4.0, recording!("maeve")),
        of("qw_alfie", "Alfie", British, None, Man, 1.0, recording!("alfie")),
        of("qw_bram", "Bram", British, None, Man, -1.3, recording!("bram")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts() -> Parts {
        Parts { helper: "helper".into(), library: "library".into(), drivers: None }
    }

    #[test]
    fn they_stand_after_storyteller_and_before_standard_in_full_detail() {
        let ids: Vec<&str> = all(&parts()).iter().map(|level| level.id).collect();
        assert_eq!(ids, ["standard", "storyteller", "ming", "qwen", "better"]);
    }

    /// As in `readaloud_core::levels`, whose test does not know of these.
    #[test]
    fn no_id_no_file_and_no_voice_is_there_twice() {
        let all = all(&parts());
        for (at, level) in all.iter().enumerate() {
            for other in &all[..at] {
                assert!(level.id != other.id && level.engine != other.engine);
                let files =
                    |level: &Level| level.assets.iter().map(|asset| asset.file.clone()).collect::<Vec<_>>();
                assert!(files(level).iter().all(|file| !files(other).contains(file)), "{}", level.id);
                let is_new = |voice: &speech::Voice| other.voices.iter().all(|one| one.id != voice.id);
                assert!(level.voices.iter().all(is_new) || level.voices == other.voices, "{}", level.id);
            }
            let mut names: Vec<&str> = level.voices.iter().map(|voice| voice.name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), level.voices.len(), "a name is there twice in {}", level.id);
        }
    }

    #[test]
    fn each_is_known_by_the_rules_it_reads_by_and_asks_for_more_memory_than_its_file_has() {
        for level in on_a_card(&parts()) {
            assert!(level.engine.ends_with(&format!("-read{}", reading())), "{}", level.engine);
            let Needs::Card { memory_mb } = level.needs else { panic!("{} needs a card", level.id) };
            assert!(memory_mb << 20 > level.bytes());
        }
    }

    #[test]
    fn every_recording_is_one_that_qwen_can_speak_like() {
        for one in qwens() {
            let VoiceSource::Recording { samples, words } = one.from else { panic!("{:?}", one.voice) };
            let seconds = samples.len() as f64 / f64::from(SAMPLE_RATE);
            assert!((6.0..16.0).contains(&seconds), "{}: {seconds} s", one.voice.name);
            let rate = words.split_whitespace().count() as f64 / seconds;
            assert!((1.5..4.0).contains(&rate), "{}: {rate} words a second", one.voice.name);
        }
        let mings: Vec<_> = mings().into_iter().map(|one| one.from).collect();
        assert!(mings.iter().all(|from| matches!(from, VoiceSource::BuiltIn(_))));
    }
}
