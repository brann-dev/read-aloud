//! What the window is told, and a phone's page, as JSON. The TypeScript side of every type here is in
//! `src/backend/types.ts`: change both together.

use std::sync::Arc;
use std::time::Duration;

use readaloud_core::levels::{Fit, Keeps};
use readaloud_core::models::FetchError;
use readaloud_core::speech::{Accent, Lacks, NotAWord, Origin, Speaker, SpeechError};
use readaloud_library::{DocumentId, FailureKind, LibraryError, SavingFailureKind};
use readaloud_player::Sleep;
use readaloud_voices::cards::{Suits, WhyNot};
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
    SleepTimer(SleepTimer),
    /// For whoever listens elsewhere: the window has heard it as the playback.
    Heard(Heard),
    Phones(Phones),
    Savings(Vec<Saving>),
    Updates(Updates),
    Quality(Quality),
    OwnWords(Vec<OwnWord>),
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
            accent: match (voice.origin, voice.accent) {
                (Some(Origin::Ireland), _) => "irish",
                (Some(Origin::Scotland), _) => "scottish",
                (None, Accent::American) => "american",
                (None, Accent::British) => "british",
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
    FolderGone,
    FolderLocked,
    NameTaken,
    StillNeeded,
    NoWord,
    NoSpelling,
    /// The voices need a graphics card, and there is none that they can use, or none any more.
    NoCard,
    /// Other programs have too much of its memory.
    CardBusy,
    /// It cannot be used for another reason, which `detail` has.
    CardTrouble,
    Other,
}

/// Something went wrong. The window chooses the words from `kind`; `detail` is for a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{kind:?}: {detail}")]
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
            readaloud_player::Problem::Unavailable { lacks, .. } => (*lacks).into(),
            readaloud_player::Problem::NotReady | readaloud_player::Problem::Speech(_) => ProblemKind::Other,
        };
        Self { kind, detail: problem.to_string() }
    }
}

impl From<Lacks> for ProblemKind {
    fn from(lacks: Lacks) -> Self {
        match lacks {
            Lacks::Card => Self::NoCard,
            Lacks::CardMemory => Self::CardBusy,
            Lacks::Program => Self::CardTrouble,
        }
    }
}

impl From<&SpeechError> for Problem {
    fn from(error: &SpeechError) -> Self {
        let kind = match error {
            SpeechError::Unavailable { lacks, .. } => (*lacks).into(),
            _ => ProblemKind::Other,
        };
        Self { kind, detail: error.to_string() }
    }
}

impl From<NotAWord> for Problem {
    fn from(error: NotAWord) -> Self {
        let kind = match error {
            NotAWord::NoWord => ProblemKind::NoWord,
            NotAWord::NoSpelling => ProblemKind::NoSpelling,
            NotAWord::TooLong => ProblemKind::Other,
        };
        Self { kind, detail: error.to_string() }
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

impl From<&readaloud_library::SavingFailure> for Problem {
    fn from(failure: &readaloud_library::SavingFailure) -> Self {
        let kind = match failure.kind {
            SavingFailureKind::NoSpace => ProblemKind::NoSpace,
            SavingFailureKind::FolderGone => ProblemKind::FolderGone,
            SavingFailureKind::FolderLocked => ProblemKind::FolderLocked,
            SavingFailureKind::NameTaken => ProblemKind::NameTaken,
            SavingFailureKind::NoCard => ProblemKind::NoCard,
            SavingFailureKind::CardBusy => ProblemKind::CardBusy,
            SavingFailureKind::CardTrouble => ProblemKind::CardTrouble,
            SavingFailureKind::Other => ProblemKind::Other,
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

/// How far somebody has come in a document, wherever they listen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    pub id: DocumentId,
    /// `None` at the end of it.
    pub place: Option<Place>,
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
    /// A guess while the end of the sentence is still being made, and `words` has then only
    /// those that have been. It is sent again with every piece that is ready.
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

/// What the sleep timer can be set to. As JSON it is a word, or the minutes as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SleepChoice {
    Off,
    EndOfChapter,
    #[serde(untagged)]
    Minutes(u32),
}

impl SleepChoice {
    /// In the order the window offers them.
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Minutes(15),
        Self::Minutes(30),
        Self::Minutes(45),
        Self::Minutes(60),
        Self::EndOfChapter,
    ];

    /// The same as the player takes it.
    pub fn sleep(self) -> Option<Sleep> {
        match self {
            Self::Off => None,
            Self::EndOfChapter => Some(Sleep::EndOfChapter),
            Self::Minutes(minutes) => Some(Sleep::After(Duration::from_secs(u64::from(minutes) * 60))),
        }
    }
}

/// How the sleep timer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepTimer {
    pub choice: SleepChoice,
    pub minutes_left: Option<u32>,
}

impl From<Option<readaloud_player::SleepTimer>> for SleepTimer {
    fn from(timer: Option<readaloud_player::SleepTimer>) -> Self {
        let choice = match timer.map(|timer| timer.set) {
            None => SleepChoice::Off,
            Some(Sleep::EndOfChapter) => SleepChoice::EndOfChapter,
            Some(Sleep::After(time)) => {
                SleepChoice::Minutes(u32::try_from(time.as_secs() / 60).unwrap_or(u32::MAX))
            }
        };
        Self { choice, minutes_left: timer.and_then(|timer| timer.minutes_left) }
    }
}

/// Listening on a phone, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Phones {
    pub listening: Listening,
    /// The one that was added last comes first.
    pub paired: Vec<Phone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Listening {
    Off,
    On {
        /// Where a phone finds this computer. `None` while it is in no home's network.
        address: Option<String>,
        code: Option<PhoneCode>,
    },
    Failed {
        problem: Problem,
    },
}

/// The picture to point a phone at: an SVG path over a square with sides of `size`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneCode {
    pub size: usize,
    pub path: String,
}

/// A phone that was let in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Phone {
    pub id: u32,
    pub kind: PhoneKind,
    /// Milliseconds since 1970.
    pub paired_at: i64,
}

/// What the phone says it is. It decides nothing but what it is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhoneKind {
    Iphone,
    Ipad,
    Android,
    Other,
}

/// The levels of voice quality, and which one speaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    /// In the order to offer them. The first is there on every computer.
    pub levels: Vec<Level>,
    pub using: &'static str,
    /// The one that is to speak as soon as it is here and open.
    pub next: Option<&'static str>,
    /// The one that speaks does not keep up with the listener, and this one would.
    pub go_back_to: Option<&'static str>,
    /// One that takes a while to begin is being got ready.
    pub getting_ready: Option<GettingReady>,
    /// The one that was chosen cannot speak now, and the first one does in its place.
    pub stands_in: Option<StandsIn>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GettingReady {
    pub level: &'static str,
    /// For the first time on this computer, which takes longer than ever again.
    pub first: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StandsIn {
    /// Who cannot, and why.
    pub level: &'static str,
    pub problem: Problem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub id: &'static str,
    /// What is fetched for it, and the room it takes.
    pub bytes: u64,
    /// Those that it has, in the order to offer them.
    pub voices: Vec<Voice>,
    /// The one of them that reads in it, or would.
    pub voice: String,
    /// Whether the word that is being said can be marked.
    pub marks_words: bool,
    /// `None` until this computer has spoken long enough to tell. What a level that needs a graphics card
    /// makes of this is only known when it has spoken.
    pub keeps_up: Option<KeepsUp>,
    /// Of one that needs a graphics card: what is to be expected of this computer's.
    pub card: Option<CardFit>,
    #[serde(flatten)]
    pub state: LevelState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum LevelState {
    Absent,
    Fetching {
        done_bytes: u64,
    },
    /// It is not whole: somebody has stopped it, or `problem` did.
    Stopped {
        done_bytes: u64,
        problem: Option<Problem>,
    },
    Here,
}

/// How well this computer keeps up with a level at normal speed, and at twice that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeepsUp {
    pub normal: &'static str,
    pub double: &'static str,
    /// Otherwise it is an estimate, from how fast another level speaks here.
    pub measured: bool,
}

/// How a level that needs a graphics card suits the one of this computer. It is known before the level is
/// here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "fit", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum CardFit {
    /// It has not been looked at yet.
    Looking,
    Well,
    /// It may be too slow.
    Perhaps,
    No {
        why: &'static str,
        /// How much memory the level needs, and how much there is where that is too little.
        needs_mb: u64,
        has_mb: Option<u64>,
    },
}

impl CardFit {
    pub fn new(suits: Suits, needs_mb: u64) -> Self {
        let no = |why| Self::No { why, needs_mb, has_mb: None };
        match suits {
            Suits::Well => Self::Well,
            Suits::Perhaps => Self::Perhaps,
            Suits::No(WhyNot::NoCard) => no("no-card"),
            Suits::No(WhyNot::TooLittleMemory { has_mb }) => {
                Self::No { why: "too-little-memory", needs_mb, has_mb: Some(has_mb) }
            }
            Suits::No(WhyNot::CannotStart) => no("cannot-start"),
            Suits::No(WhyNot::OlderSystem) => no("older-system"),
        }
    }
}

impl From<Fit> for KeepsUp {
    fn from(Fit { normal, double, measured }: Fit) -> Self {
        let word = |keeps| match keeps {
            Keeps::Well => "well",
            Keeps::Just => "just",
            Keeps::Not => "not",
        };
        Self { normal: word(normal), double: word(double), measured }
    }
}

/// A word of the person's own, and how it is said, both as they typed them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnWord {
    pub word: String,
    pub said: String,
}

/// What saving a document as MP3 files would come to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavingPlan {
    pub folder: Folder,
    /// The file or the folder that is made in it.
    pub name: String,
    pub chapters: usize,
    /// How many of the chapters are there already, as they are to be.
    pub there: usize,
    pub replaces: Option<Replaced>,
    pub voice: String,
    /// The level of voice quality, by its id.
    pub level: &'static str,
    pub estimated_ms: u64,
    pub bytes: u64,
    pub takes_ms: Option<u64>,
    /// Why it cannot be saved there.
    pub problem: Option<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub name: String,
    pub path: String,
}

/// Files of an earlier saving that go when the first new one is ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replaced {
    pub files: usize,
    /// Who reads them, each voice once.
    pub voices: Vec<String>,
    /// In which levels of voice quality, each once. None of a level that there is no more.
    pub levels: Vec<&'static str>,
}

/// A document that is being saved as MP3 files, is to be, or was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saving {
    pub id: DocumentId,
    pub title: String,
    pub chapters: usize,
    pub done: usize,
    #[serde(flatten)]
    pub state: SavingState,
}

/// The version of the app that runs, and what is known of a newer one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Updates {
    pub version: String,
    pub newer: Newer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum SavingState {
    Waiting,
    Running { chapter: usize, done_ms: u64, whole_ms: u64, left_ms: Option<u64> },
    Stopped,
    Failed { problem: Problem },
    Finished { audio_ms: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Newer {
    /// This copy was not installed, as while the app is worked on: nothing is looked for.
    Off,
    /// Nobody has looked yet.
    Unknown,
    Looking,
    /// There was none newer than this one when somebody last looked.
    Newest,
    Fetching {
        version: String,
        done_bytes: u64,
        total_bytes: Option<u64>,
    },
    /// It is on this computer, and takes this one's place when the app is started again.
    Ready {
        version: String,
    },
    Restarting {
        version: String,
    },
    /// The person has to get it: this copy does not replace itself, or tried and could not.
    ByHand {
        version: String,
        problem: Option<Problem>,
    },
    Failed {
        problem: Problem,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use readaloud_core::levels;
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
    fn the_window_offers_what_the_sleep_timer_can_be_set_to() {
        let choices = serde_json::to_string(&SleepChoice::ALL).unwrap().replace(',', ", ");
        let offered = format!("SLEEP_CHOICES = {choices}");
        assert!(include_str!("../../src/backend/types.ts").contains(&offered), "{offered}");
        for choice in SleepChoice::ALL {
            let sent = serde_json::to_value(choice).unwrap();
            assert_eq!(serde_json::from_value::<SleepChoice>(sent).unwrap(), choice);
        }
        assert!(serde_json::from_value::<SleepChoice>(json!("never")).is_err());
    }

    #[test]
    fn the_sleep_timer_is_written_as_the_window_reads_it() {
        let written = |set: Option<Sleep>, minutes_left| {
            let timer = set.map(|set| readaloud_player::SleepTimer { set, minutes_left });
            serde_json::to_value(SleepTimer::from(timer)).unwrap()
        };
        assert_eq!(written(None, None), json!({"choice": "off", "minutesLeft": null}));
        let chapter = written(SleepChoice::EndOfChapter.sleep(), None);
        assert_eq!(chapter, json!({"choice": "end-of-chapter", "minutesLeft": null}));
        let minutes = written(SleepChoice::Minutes(45).sleep(), Some(12));
        assert_eq!(minutes, json!({"choice": 45, "minutesLeft": 12}));
    }

    #[test]
    fn phones_are_written_as_the_window_reads_them() {
        let written = |listening| {
            let paired = vec![Phone { id: 3, kind: PhoneKind::Iphone, paired_at: 5 }];
            serde_json::to_value(Phones { listening, paired }).unwrap()
        };
        assert_eq!(
            written(Listening::Off),
            json!({"listening": {"state": "off"}, "paired": [{"id": 3, "kind": "iphone", "pairedAt": 5}]})
        );
        let code = Some(PhoneCode { size: 29, path: "M4 4h7v1h-7z".to_string() });
        let on = Listening::On { address: Some("http://192.168.1.20:14350".to_string()), code };
        assert_eq!(
            written(on)["listening"],
            json!({
                "state": "on", "address": "http://192.168.1.20:14350",
                "code": {"size": 29, "path": "M4 4h7v1h-7z"}
            })
        );
        let failed = Listening::Failed { problem: Problem::other("taken") };
        assert_eq!(written(failed)["listening"]["problem"]["detail"], "taken");
    }

    #[test]
    fn a_saving_is_written_as_the_window_reads_it() {
        let written = |state| {
            let saving = Saving { id: 7, title: "Book".to_string(), chapters: 3, done: 1, state };
            serde_json::to_value(saving).unwrap()
        };
        assert_eq!(
            written(SavingState::Running { chapter: 1, done_ms: 40, whole_ms: 90, left_ms: None }),
            json!({
                "id": 7, "title": "Book", "chapters": 3, "done": 1,
                "state": "running", "chapter": 1, "doneMs": 40, "wholeMs": 90, "leftMs": null
            })
        );
        assert_eq!(written(SavingState::Waiting)["state"], "waiting");
        assert_eq!(written(SavingState::Finished { audio_ms: 5 })["audioMs"], 5);
        let failure = readaloud_library::SavingFailure {
            kind: SavingFailureKind::FolderGone,
            detail: "no disk".to_string(),
        };
        let failed = written(SavingState::Failed { problem: (&failure).into() });
        assert_eq!(failed["state"], "failed");
        assert_eq!(failed["problem"], json!({"kind": "folder-gone", "detail": "no disk"}));
    }

    #[test]
    fn the_plan_of_a_saving_is_written_as_the_window_reads_it() {
        let plan = SavingPlan {
            folder: Folder { name: "Music".to_string(), path: "/home/ruth/Music".to_string() },
            name: "Book".to_string(),
            chapters: 3,
            there: 0,
            replaces: Some(Replaced {
                files: 2,
                voices: vec!["bf_emma".to_string()],
                levels: vec!["standard"],
            }),
            voice: "af_heart".to_string(),
            level: "better",
            estimated_ms: 60_000,
            bytes: 720_000,
            takes_ms: Some(9000),
            problem: Some(Problem { kind: ProblemKind::NameTaken, detail: "x".to_string() }),
        };
        assert_eq!(
            serde_json::to_value(plan).unwrap(),
            json!({
                "folder": {"name": "Music", "path": "/home/ruth/Music"}, "name": "Book", "chapters": 3,
                "there": 0, "replaces": {"files": 2, "voices": ["bf_emma"], "levels": ["standard"]},
                "voice": "af_heart", "level": "better",
                "estimatedMs": 60_000, "bytes": 720_000, "takesMs": 9000,
                "problem": {"kind": "name-taken", "detail": "x"}
            })
        );
    }

    fn heart() -> Voice {
        Voice::from(&levels::all()[0].voices[0])
    }

    #[test]
    fn the_voice_quality_is_written_as_the_window_reads_it() {
        let written = |state| {
            let fit = Fit { normal: Keeps::Well, double: Keeps::Just, measured: false };
            let level = Level {
                id: "better",
                bytes: 9,
                voices: vec![heart()],
                voice: "af_heart".to_string(),
                marks_words: true,
                keeps_up: Some(fit.into()),
                card: Some(CardFit::new(Suits::No(WhyNot::TooLittleMemory { has_mb: 4096 }), 4500)),
                state,
            };
            let quality = Quality {
                levels: vec![level],
                using: "standard",
                next: Some("better"),
                go_back_to: None,
                getting_ready: Some(GettingReady { level: "better", first: true }),
                stands_in: Some(StandsIn {
                    level: "better",
                    problem: Problem { kind: ProblemKind::CardBusy, detail: "x".to_string() },
                }),
            };
            serde_json::to_value(quality).unwrap()
        };
        assert_eq!(
            written(LevelState::Fetching { done_bytes: 3 }),
            json!({
                "levels": [{
                    "id": "better", "bytes": 9, "marksWords": true, "state": "fetching", "doneBytes": 3,
                    "voices": [{"id": "af_heart", "name": "Heart", "accent": "american", "speaker": "woman"}],
                    "voice": "af_heart",
                    "keepsUp": {"normal": "well", "double": "just", "measured": false},
                    "card": {"fit": "no", "why": "too-little-memory", "needsMb": 4500, "hasMb": 4096}
                }],
                "using": "standard", "next": "better", "goBackTo": null,
                "gettingReady": {"level": "better", "first": true},
                "standsIn": {"level": "better", "problem": {"kind": "card-busy", "detail": "x"}}
            })
        );
        let fits = [(Suits::Well, "well"), (Suits::Perhaps, "perhaps")];
        for (suits, fit) in fits {
            assert_eq!(serde_json::to_value(CardFit::new(suits, 9)).unwrap(), json!({"fit": fit}));
        }
        assert_eq!(serde_json::to_value(CardFit::Looking).unwrap(), json!({"fit": "looking"}));
        assert_eq!(written(LevelState::Absent)["levels"][0]["state"], "absent");
        assert_eq!(written(LevelState::Here)["levels"][0]["state"], "here");
        let stopped = LevelState::Stopped { done_bytes: 4, problem: Some(Problem::other("x")) };
        assert_eq!(written(stopped)["levels"][0]["problem"]["detail"], "x");
    }

    /// The window has words for every level, by its id.
    #[test]
    fn the_window_knows_every_level_of_voice_quality() {
        let ids: Vec<String> =
            crate::testing::all_levels().iter().map(|level| format!("{:?}", level.id)).collect();
        let known = format!("LEVELS = [{}]", ids.join(", "));
        assert!(include_str!("../../src/backend/types.ts").contains(&known), "{known}");
    }

    #[test]
    fn a_newer_version_is_written_as_the_window_reads_it() {
        let written = |newer| serde_json::to_value(Updates { version: "0.1.0".to_string(), newer }).unwrap();
        assert_eq!(written(Newer::Newest), json!({"version": "0.1.0", "newer": {"state": "newest"}}));
        let version = || "0.2.0".to_string();
        let fetching = Newer::Fetching { version: version(), done_bytes: 3, total_bytes: None };
        assert_eq!(
            written(fetching)["newer"],
            json!({"state": "fetching", "version": "0.2.0", "doneBytes": 3, "totalBytes": null})
        );
        let by_hand = Newer::ByHand { version: version(), problem: Some(Problem::other("read-only")) };
        assert_eq!(
            written(by_hand)["newer"],
            json!({
                "state": "by-hand", "version": "0.2.0",
                "problem": {"kind": "other", "detail": "read-only"}
            })
        );
    }

    #[test]
    fn a_voice_is_written_in_small_letters() {
        let voice = readaloud_core::speech::Voice {
            id: "bf_emma".to_string(),
            name: "Emma".to_string(),
            accent: Accent::British,
            origin: None,
            speaker: Speaker::Woman,
        };
        assert_eq!(
            serde_json::to_value(Voice::from(&voice)).unwrap(),
            json!({"id": "bf_emma", "name": "Emma", "accent": "british", "speaker": "woman"})
        );
        let from_dublin = readaloud_core::speech::Voice { origin: Some(Origin::Ireland), ..voice };
        assert_eq!(Voice::from(&from_dublin).accent, "irish");
    }
}
