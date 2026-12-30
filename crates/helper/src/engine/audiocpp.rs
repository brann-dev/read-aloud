//! Ming and Qwen, spoken by audio.cpp.

use std::path::Path;

use super::library::{CardFound, INVALID, Library, OUT_OF_MEMORY, OpenError, Refused, Session};
use super::{Ended, Engine, EngineError, Heard, Voice};
use crate::protocol::{Card, CardKind, EngineKind, Failure, SAMPLE_RATE};

pub struct AudioCpp {
    library: Library,
    open: Option<(EngineKind, Session)>,
}

/// So many voices are worked out once and kept, as long as the voice file is open. Ming keeps one, always.
const VOICES_KEPT: &str = "8";

/// The voices that Ming's file has in it for English. Asked for another, it would speak in just any.
const MINGS_OWN: [&str; 4] = ["UK_George", "UK_Charlotte", "US_Emma", "US_James"];

impl AudioCpp {
    pub fn load(folder: &Path) -> Result<Self, EngineError> {
        let library = Library::load(folder).map_err(|reason| EngineError::new(Failure::NoEngine, reason))?;
        Ok(Self { library, open: None })
    }

    fn found(&self) -> Result<Vec<CardFound>, EngineError> {
        self.library.cards().map_err(|reason| EngineError::new(Failure::Engine, reason))
    }
}

impl Engine for AudioCpp {
    fn cards(&mut self) -> Result<Vec<Card>, EngineError> {
        Ok(self.found()?.into_iter().map(told).collect())
    }

    fn open(&mut self, engine: EngineKind, file: &Path, card: Option<u32>) -> Result<(), EngineError> {
        self.open = None;
        let on = match card {
            None => ("cpu".to_string(), 0),
            Some(number) => {
                let found = self.found()?.into_iter().find(|card| card.number == number);
                let missing = || EngineError::new(Failure::Asked, format!("there is no card {number}"));
                (found.ok_or_else(missing)?.backend, number)
            }
        };
        let (family, options): (_, &[_]) = match engine {
            EngineKind::Ming => ("ming3_tts", &[]),
            EngineKind::Qwen => ("qwen3_tts", &[("qwen3_tts.voice_prompt_cache_slots", VOICES_KEPT)]),
        };
        let session = Session::open(self.library, family, file, (&on.0, on.1), options).map_err(|error| {
            let (failure, refused) = match error {
                OpenError::File(refused) if refused.status != OUT_OF_MEMORY => (Failure::FileWrong, refused),
                // That a file ends too early is noticed only when it is put on the card.
                OpenError::Card(refused) if refused.reason.starts_with("GGUF ") => {
                    (Failure::FileWrong, refused)
                }
                OpenError::File(refused) | OpenError::Card(refused) => (Failure::Engine, refused),
            };
            EngineError::new(failure, refused.reason)
        })?;
        self.open = Some((engine, session));
        Ok(())
    }

    fn speak(
        &mut self,
        voice: &Voice,
        text: &str,
        take: u32,
        heard: &mut Heard,
    ) -> Result<Ended, EngineError> {
        let Some((engine, session)) = &mut self.open else {
            return Err(EngineError::new(Failure::Asked, "no voice file is open"));
        };
        let (first, mut options): (u32, Vec<(&str, &str)>) = match engine {
            // The app cuts the text. Cut here once more, it would be cut without regard to sentences.
            EngineKind::Ming => (1895, vec![("raw_text", "true")]),
            EngineKind::Qwen => (7, vec![("max_tokens", "4000")]),
        };
        // Everything begins from the same noise: what was spoken once can be kept, and a piece does not
        // depend on what was said before it. Another take is another noise.
        let seed = first.wrapping_add(take).to_string();
        options.push(("seed", &seed));
        let recording = match (voice, engine) {
            (Voice::BuiltIn(name), EngineKind::Ming) if MINGS_OWN.contains(&name.as_str()) => {
                options.extend([("template_name", "ip"), ("voice_id", name)]);
                None
            }
            (Voice::BuiltIn(name), _) => {
                return Err(EngineError::new(Failure::Asked, format!("the voice file has no voice {name}")));
            }
            (Voice::Recorded { recording, words }, _) => {
                options.push(("reference_text", words));
                Some((recording.as_slice(), SAMPLE_RATE))
            }
        };
        match session.speak(text, recording, &options, heard) {
            Ok(true) => Ok(Ended::Said),
            Ok(false) => Ok(Ended::BrokenOff),
            // The library's word for what is wrong with a request, such as a voice that it does not know.
            Err(Refused { status: INVALID, reason }) => Err(EngineError::new(Failure::Asked, reason)),
            Err(Refused { reason, .. }) => Err(EngineError::new(Failure::Engine, reason)),
        }
    }
}

fn told(card: CardFound) -> Card {
    let kind = match (card.backend.as_str(), card.kind.as_str()) {
        ("metal", _) => CardKind::Apple,
        (_, "IGPU") => CardKind::BuiltIn,
        _ => CardKind::Separate,
    };
    let mb = |bytes: Option<u64>| bytes.map(|bytes| bytes / (1024 * 1024));
    Card { number: card.number, name: card.name, kind, memory_mb: mb(card.memory), free_mb: mb(card.free) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_told_of_by_what_it_is() {
        let found = |backend: &str, kind: &str, memory| CardFound {
            backend: backend.into(),
            number: 1,
            name: "A Card".into(),
            kind: kind.into(),
            memory,
            free: None,
        };
        let card = told(found("vulkan", "GPU", Some(8 << 30)));
        assert_eq!((card.kind, card.memory_mb, card.free_mb), (CardKind::Separate, Some(8192), None));
        assert_eq!(told(found("vulkan", "IGPU", None)).kind, CardKind::BuiltIn);
        assert_eq!(told(found("metal", "GPU", None)).kind, CardKind::Apple);
    }

    #[test]
    fn a_folder_without_the_library_is_an_error() {
        let nowhere = std::env::temp_dir().join("there-is-no-such-folder");
        let error = AudioCpp::load(&nowhere).map(drop).expect_err("there is nothing");
        assert_eq!(error.failure, Failure::NoEngine);
    }
}
