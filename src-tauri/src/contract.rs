//! What the window is told, as JSON. The TypeScript side of every type here is in
//! `src/backend/types.ts`: change both together.

use readaloud_core::models::FetchError;
use readaloud_core::speech::{Accent, Speaker};
use readaloud_core::text::utf16_offset;
use readaloud_player::Status;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub accent: &'static str,
    pub speaker: &'static str,
}

impl From<&readaloud_core::speech::Voice> for Voice {
    fn from(voice: &readaloud_core::speech::Voice) -> Self {
        Self {
            id: voice.id.clone(),
            name: voice.name.clone(),
            accent: match voice.accent {
                Accent::American => "american",
                Accent::British => "british",
            },
            speaker: match voice.speaker {
                Speaker::Woman => "woman",
                Speaker::Man => "man",
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProblemKind {
    Offline,
    Interrupted,
    NoSpace,
    Damaged,
    NoSpeakers,
    Other,
}

/// Something went wrong. The window chooses the words from `kind`; `detail` is for a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub kind: ProblemKind,
    pub detail: String,
}

impl Problem {
    pub fn other(detail: impl std::fmt::Display) -> Self {
        Self { kind: ProblemKind::Other, detail: detail.to_string() }
    }
}

impl From<&FetchError> for Problem {
    fn from(error: &FetchError) -> Self {
        let kind = match error {
            FetchError::Unreachable { .. } => ProblemKind::Offline,
            FetchError::Interrupted { .. } => ProblemKind::Interrupted,
            FetchError::NoSpace { .. } => ProblemKind::NoSpace,
            FetchError::Damaged { .. } => ProblemKind::Damaged,
            FetchError::Stopped | FetchError::Refused { .. } | FetchError::File { .. } => ProblemKind::Other,
        };
        Self { kind, detail: error.to_string() }
    }
}

impl From<&readaloud_player::Problem> for Problem {
    fn from(problem: &readaloud_player::Problem) -> Self {
        let kind = match problem {
            readaloud_player::Problem::NoSpeakers(_) => ProblemKind::NoSpeakers,
            readaloud_player::Problem::NotReady | readaloud_player::Problem::Speech(_) => ProblemKind::Other,
        };
        Self { kind, detail: problem.to_string() }
    }
}

/// Getting the voices onto this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Setup {
    Needed { total_bytes: u64 },
    Downloading { done_bytes: u64, total_bytes: u64 },
    Failed { problem: Problem, done_bytes: u64, total_bytes: u64 },
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sentence {
    pub text: String,
    pub paragraph: usize,
    pub estimated_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub title: String,
    pub sentences: Vec<Sentence>,
}

/// One word of the sentence being spoken. `start` and `end` count as JavaScript counts a
/// string, in UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub start: usize,
    pub end: usize,
    pub start_ms: u32,
    pub end_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spoken {
    pub sentence: usize,
    pub position_ms: u32,
    pub duration_ms: u32,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Playback {
    Idle,
    Preparing { sentence: usize },
    Playing(Spoken),
    Paused(Spoken),
    Finished,
    Failed { sentence: usize, problem: Problem },
}

impl Playback {
    /// `texts` are the sentences of the document that is open: the player counts a
    /// word's place in bytes, the window in UTF-16 units.
    pub fn from_status(status: &Status, texts: &[String]) -> Self {
        let spoken = |spoken: &readaloud_player::Spoken| {
            let text = texts.get(spoken.sentence).map_or("", String::as_str);
            Spoken {
                sentence: spoken.sentence,
                position_ms: spoken.position_ms,
                duration_ms: spoken.duration_ms,
                words: (spoken.words.iter())
                    .map(|word| Word {
                        start: utf16_offset(text, word.text.start),
                        end: utf16_offset(text, word.text.end),
                        start_ms: word.start_ms,
                        end_ms: word.end_ms,
                    })
                    .collect(),
            }
        };
        match status {
            Status::Idle => Self::Idle,
            Status::Preparing { sentence } => Self::Preparing { sentence: *sentence },
            Status::Playing(heard) => Self::Playing(spoken(heard)),
            Status::Paused(heard) => Self::Paused(spoken(heard)),
            Status::Finished => Self::Finished,
            Status::Failed { sentence, problem } => {
                Self::Failed { sentence: *sentence, problem: problem.into() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use readaloud_core::speech::WordTiming;
    use serde_json::json;

    #[test]
    fn setup_is_written_as_the_window_reads_it() {
        assert_eq!(serde_json::to_value(Setup::Ready).unwrap(), json!({"state": "ready"}));
        assert_eq!(
            serde_json::to_value(Setup::Downloading { done_bytes: 3, total_bytes: 9 }).unwrap(),
            json!({"state": "downloading", "doneBytes": 3, "totalBytes": 9})
        );
        let failed = Setup::Failed {
            problem: Problem { kind: ProblemKind::NoSpace, detail: "full".to_string() },
            done_bytes: 1,
            total_bytes: 9,
        };
        assert_eq!(
            serde_json::to_value(failed).unwrap(),
            json!({"state": "failed", "problem": {"kind": "no-space", "detail": "full"}, "doneBytes": 1, "totalBytes": 9})
        );
    }

    #[test]
    fn playback_is_written_as_the_window_reads_it() {
        let status = Status::Playing(readaloud_player::Spoken {
            sentence: 2,
            position_ms: 40,
            duration_ms: 900,
            words: vec![WordTiming { text: 6..8, start_ms: 500, end_ms: 800 }],
        });
        // The accented letter is two bytes and one UTF-16 unit.
        let texts = ["".to_string(), "".to_string(), "caf\u{e9} ok".to_string()];
        assert_eq!(
            serde_json::to_value(Playback::from_status(&status, &texts)).unwrap(),
            json!({
                "state": "playing", "sentence": 2, "positionMs": 40, "durationMs": 900,
                "words": [{"start": 5, "end": 7, "startMs": 500, "endMs": 800}]
            })
        );
        assert_eq!(serde_json::to_value(Playback::Idle).unwrap(), json!({"state": "idle"}));
        assert_eq!(
            serde_json::to_value(Playback::Preparing { sentence: 4 }).unwrap(),
            json!({"state": "preparing", "sentence": 4})
        );
    }

    #[test]
    fn a_sentence_the_document_does_not_have_gets_no_wrong_places() {
        let status = Status::Paused(readaloud_player::Spoken {
            sentence: 9,
            position_ms: 0,
            duration_ms: 0,
            words: vec![WordTiming { text: 3..5, start_ms: 0, end_ms: 1 }],
        });
        let Playback::Paused(spoken) = Playback::from_status(&status, &[]) else { panic!("paused") };
        assert_eq!((spoken.words[0].start, spoken.words[0].end), (0, 0));
    }

    #[test]
    fn problems_get_the_kind_the_window_has_words_for() {
        let offline = FetchError::Unreachable { url: "u".to_string(), reason: "r".to_string() };
        assert_eq!(Problem::from(&offline).kind, ProblemKind::Offline);
        let cut = FetchError::Interrupted { got: 1, expected: 2 };
        assert_eq!(Problem::from(&cut).kind, ProblemKind::Interrupted);
        let silent = readaloud_player::Problem::NoSpeakers("none".to_string());
        assert_eq!(Problem::from(&silent).kind, ProblemKind::NoSpeakers);
    }

    #[test]
    fn a_voice_is_written_in_small_letters() {
        let voice = readaloud_core::speech::Voice {
            id: "bf_emma".to_string(),
            name: "Emma".to_string(),
            accent: Accent::British,
            speaker: Speaker::Woman,
        };
        assert_eq!(
            serde_json::to_value(Voice::from(&voice)).unwrap(),
            json!({"id": "bf_emma", "name": "Emma", "accent": "british", "speaker": "woman"})
        );
    }
}
