//! What the window is told, as JSON. The TypeScript side of every type here is in
//! `src/backend/types.ts`: change both together.

use std::sync::Arc;

use readaloud_core::models::FetchError;
use readaloud_core::speech::{Accent, Speaker};
use readaloud_library::{DocumentId, FailureKind, LibraryError};
use serde::{Deserialize, Serialize};

/// What the window is told without having asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Setup(Setup),
    Library(Library),
    Reading(Option<Reading>),
    Playback(Playback),
    /// The voice whose sample sounds, or that none does any more.
    Sample(Option<String>),
}

pub type Tell = Arc<dyn Fn(Event) + Send + Sync>;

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
    LibraryNewer,
    LibraryDamaged,
    UnknownFile,
    CopyProtected,
    Password,
    TooLarge,
    PicturesOnly,
    NoArticle,
    PageUnreachable,
    NoWords,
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

impl From<&LibraryError> for Problem {
    fn from(error: &LibraryError) -> Self {
        let kind = match error {
            LibraryError::Newer { .. } => ProblemKind::LibraryNewer,
            // Damage found after the start is only a reason why something did not work: that
            // the file was put aside and a new one begun is said by whoever did that.
            _ => ProblemKind::Other,
        };
        Self { kind, detail: error.to_string() }
    }
}

impl From<&readaloud_library::Failure> for Problem {
    fn from(failure: &readaloud_library::Failure) -> Self {
        let kind = match failure.kind {
            FailureKind::UnknownFile => ProblemKind::UnknownFile,
            FailureKind::CopyProtected => ProblemKind::CopyProtected,
            FailureKind::Password => ProblemKind::Password,
            FailureKind::TooLarge => ProblemKind::TooLarge,
            FailureKind::PicturesOnly => ProblemKind::PicturesOnly,
            FailureKind::NoArticle => ProblemKind::NoArticle,
            FailureKind::PageUnreachable => ProblemKind::PageUnreachable,
            FailureKind::NoWords => ProblemKind::NoWords,
            FailureKind::Other => ProblemKind::Other,
        };
        Self { kind, detail: failure.detail.clone() }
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

/// A line of the library's list. No text: a library can be many books long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: DocumentId,
    pub title: String,
    pub kind: &'static str,
    pub source: Option<String>,
    pub author: Option<String>,
    /// Milliseconds since 1970, as JavaScript counts time.
    pub added_at: i64,
    #[serde(flatten)]
    pub state: EntryState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum EntryState {
    Reading,
    Failed { problem: Problem },
    Ready { estimated_ms: u64, progress: Progress },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Progress {
    NotStarted,
    Started { left_ms: u64, chapter: usize, chapters: usize },
    Finished,
}

impl From<readaloud_library::Entry> for Entry {
    fn from(entry: readaloud_library::Entry) -> Self {
        use readaloud_library::{Progress as Kept, State};
        let state = match entry.state {
            State::Reading => EntryState::Reading,
            State::Failed(failure) => EntryState::Failed { problem: (&failure).into() },
            State::Ready { estimated_ms, progress } => EntryState::Ready {
                estimated_ms,
                progress: match progress {
                    Kept::NotStarted => Progress::NotStarted,
                    Kept::Started { left_ms, chapter, chapters } => {
                        Progress::Started { left_ms, chapter, chapters }
                    }
                    Kept::Finished => Progress::Finished,
                },
            },
        };
        Self {
            id: entry.id,
            title: entry.title,
            kind: entry.kind.as_str(),
            source: entry.source,
            author: entry.author,
            added_at: entry.added_at,
            state,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub entries: Vec<Entry>,
    pub last_opened: Option<DocumentId>,
    pub problem: Option<Problem>,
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
pub struct Chapter {
    pub title: Option<String>,
    pub estimated_ms: u32,
}

/// A document as the window shows it: every chapter by name, and the sentences of one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: DocumentId,
    pub title: String,
    pub chapters: Vec<Chapter>,
    pub chapter: usize,
    pub sentences: Vec<Sentence>,
    /// Which paragraphs of that chapter are headings.
    pub headings: Vec<usize>,
    pub sentence: usize,
}

/// The document that is being read, or would be on Play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub id: DocumentId,
    pub title: String,
    pub chapter: usize,
}

/// A sentence of the document that is being read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub chapter: usize,
    pub sentence: usize,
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
    #[serde(flatten)]
    pub place: Place,
    pub position_ms: u32,
    pub duration_ms: u32,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Playback {
    Idle(Place),
    Preparing(Place),
    Playing(Spoken),
    Paused(Spoken),
    Finished,
    Failed {
        #[serde(flatten)]
        place: Place,
        problem: Problem,
    },
}

impl Playback {
    /// Where the voice is, was stopped, or would begin. Nowhere once all has been heard.
    pub fn place(&self) -> Option<Place> {
        match self {
            Self::Idle(place) | Self::Preparing(place) | Self::Failed { place, .. } => Some(*place),
            Self::Playing(spoken) | Self::Paused(spoken) => Some(spoken.place),
            Self::Finished => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use readaloud_core::speech::Speed;
    use readaloud_library::{Failure, Kind, Progress as Kept, State};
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
        let place = Place { chapter: 1, sentence: 2 };
        let spoken = Spoken {
            place,
            position_ms: 40,
            duration_ms: 900,
            words: vec![Word { start: 5, end: 7, start_ms: 500, end_ms: 800 }],
        };
        assert_eq!(
            serde_json::to_value(Playback::Playing(spoken)).unwrap(),
            json!({
                "state": "playing", "chapter": 1, "sentence": 2, "positionMs": 40, "durationMs": 900,
                "words": [{"start": 5, "end": 7, "startMs": 500, "endMs": 800}]
            })
        );
        assert_eq!(
            serde_json::to_value(Playback::Preparing(place)).unwrap(),
            json!({"state": "preparing", "chapter": 1, "sentence": 2})
        );
        assert_eq!(serde_json::to_value(Playback::Finished).unwrap(), json!({"state": "finished"}));
        assert_eq!(
            serde_json::to_value(Playback::Failed { place, problem: Problem::other("x") }).unwrap(),
            json!({
                "state": "failed", "chapter": 1, "sentence": 2,
                "problem": {"kind": "other", "detail": "x"}
            })
        );
    }

    #[test]
    fn an_entry_is_written_as_the_window_reads_it() {
        let entry = |state| readaloud_library::Entry {
            id: 7,
            title: "Report".to_string(),
            kind: Kind::Pdf,
            source: Some("report.pdf".to_string()),
            author: None,
            added_at: 1_798_000_000_000,
            state,
        };
        let written = |state| serde_json::to_value(Entry::from(entry(state))).unwrap();
        assert_eq!(
            written(State::Reading),
            json!({
                "id": 7, "title": "Report", "kind": "pdf", "source": "report.pdf", "author": null,
                "addedAt": 1_798_000_000_000_i64, "state": "reading"
            })
        );
        let failure = Failure { kind: FailureKind::PicturesOnly, detail: "12 pictures".to_string() };
        let failed = written(State::Failed(failure));
        assert_eq!(failed["state"], "failed");
        assert_eq!(failed["problem"], json!({"kind": "pictures-only", "detail": "12 pictures"}));

        let started = Kept::Started { left_ms: 900, chapter: 1, chapters: 3 };
        let ready = written(State::Ready { estimated_ms: 1200, progress: started });
        assert_eq!((&ready["state"], &ready["estimatedMs"]), (&json!("ready"), &json!(1200)));
        assert_eq!(
            ready["progress"],
            json!({"state": "started", "leftMs": 900, "chapter": 1, "chapters": 3})
        );
        let new = written(State::Ready { estimated_ms: 1200, progress: Kept::NotStarted });
        assert_eq!(new["progress"], json!({"state": "not-started"}));
    }

    #[test]
    fn a_document_is_written_as_the_window_reads_it() {
        let document = Document {
            id: 7,
            title: "Book".to_string(),
            chapters: vec![Chapter { title: Some("One".to_string()), estimated_ms: 171 }],
            chapter: 0,
            sentences: vec![Sentence { text: "One".to_string(), paragraph: 0, estimated_ms: 171 }],
            headings: vec![0],
            sentence: 0,
        };
        assert_eq!(
            serde_json::to_value(document).unwrap(),
            json!({
                "id": 7, "title": "Book", "chapters": [{"title": "One", "estimatedMs": 171}], "chapter": 0,
                "sentences": [{"text": "One", "paragraph": 0, "estimatedMs": 171}], "headings": [0],
                "sentence": 0
            })
        );
    }

    #[test]
    fn problems_get_the_kind_the_window_has_words_for() {
        let offline = FetchError::Unreachable { url: "u".to_string(), reason: "r".to_string() };
        assert_eq!(Problem::from(&offline).kind, ProblemKind::Offline);
        let cut = FetchError::Interrupted { got: 1, expected: 2 };
        assert_eq!(Problem::from(&cut).kind, ProblemKind::Interrupted);
        let silent = readaloud_player::Problem::NoSpeakers("none".to_string());
        assert_eq!(Problem::from(&silent).kind, ProblemKind::NoSpeakers);
        let newer = LibraryError::Newer { found: 9, known: 1 };
        assert_eq!(Problem::from(&newer).kind, ProblemKind::LibraryNewer);
    }

    #[test]
    fn the_window_offers_the_speeds_there_are() {
        let speeds: Vec<String> = Speed::ALL.iter().map(Speed::to_string).collect();
        let offered = format!("SPEEDS = [{}]", speeds.join(", "));
        assert!(include_str!("../../src/backend/types.ts").contains(&offered), "{offered}");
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
