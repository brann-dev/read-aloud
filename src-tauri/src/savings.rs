//! Documents on their way into MP3 files, one after another in the order they were asked for,
//! on a thread of its own.
//!
//! Whatever somebody listens to comes first (`readaloud_core::turns`). What is under way is kept
//! in the library, so that it carries on after the app was closed; how much of it there is, the
//! files themselves say (`readaloud_export`).

pub(crate) mod book;
#[cfg(test)]
mod tests;

use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use readaloud_core::kept::{Keeping, Kept};
use readaloud_core::speech::{Lacks, OwnWords, SpeechError, Stop};
use readaloud_core::turns::{Patient, Turns};
use readaloud_export::{self as export, Export, ExportError, Go};
use readaloud_library::{DocumentId, LibraryError, Saving, SavingFailure, SavingFailureKind, SavingState};

use crate::contract::{self, Event, Folder, Problem, Replaced, SavingPlan, Tell};
use crate::quality::Quality;
use crate::shelf::Shelf;
use crate::{lock, memory};
use book::{Book, SPEED, Speaker};

/// The window hears of mere progress this often at most.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);
/// While another copy of the app is saving it looks again after so long.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

/// The speech that is kept on disk, for whoever wants it. The folder is looked through when the
/// first one does, and not when the app starts.
pub struct SpeechStore {
    folder: PathBuf,
    limit: u64,
    kept: OnceLock<Arc<Kept>>,
}

impl SpeechStore {
    pub fn new(folder: PathBuf, limit: u64) -> Self {
        Self { folder, limit, kept: OnceLock::new() }
    }

    pub fn get(&self) -> Arc<Kept> {
        self.kept.get_or_init(|| Arc::new(Kept::open(&self.folder, self.limit))).clone()
    }
}

/// What saving needs of the rest of the app.
pub struct Parts {
    pub shelf: Arc<Shelf>,
    pub turns: Arc<Turns>,
    pub store: Arc<SpeechStore>,
    /// How the person wants some words said.
    pub own_words: Arc<OwnWords>,
    pub tell: Tell,
    /// Has the engine of every level.
    pub quality: Arc<Quality>,
    /// The file that is locked by the copy of the app that is saving. Two of them would undo each
    /// other's files.
    pub claim: PathBuf,
}

pub struct Savings {
    shared: Arc<Shared>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

struct Shared {
    parts: Parts,
    state: Mutex<State>,
    /// There may be something to do.
    work: Condvar,
}

#[derive(Default)]
struct State {
    /// In the order they were asked for.
    list: Vec<Listed>,
    /// The voices are here.
    ready: bool,
    claimed: Option<File>,
    /// How many have been begun since the start.
    jobs: u64,
    ended: bool,
}

struct Listed {
    saving: Saving,
    /// While it is under way.
    now: Option<Now>,
}

struct Now {
    job: u64,
    stop: Arc<Stop>,
    chapter: usize,
    done_ms: u64,
    whole_ms: u64,
    left_ms: Option<u64>,
}

struct Job {
    number: u64,
    saving: Saving,
    stop: Arc<Stop>,
}

/// Why a job ended before its end.
enum Ended {
    Stopped,
    Failed(SavingFailure),
}

impl Savings {
    /// What was under way when the app was closed carries on as soon as the voices are ready.
    pub fn start(parts: Parts) -> Self {
        // A library that cannot be read has said so already.
        let list = parts.shelf.look(|library| library.savings()).unwrap_or_default();
        let list = list.into_iter().map(|saving| Listed { saving, now: None }).collect();
        let state = Mutex::new(State { list, ..State::default() });
        let shared = Arc::new(Shared { parts, state, work: Condvar::new() });
        let working = shared.clone();
        // Without the thread everything waits for its turn, and says so.
        let worker =
            std::thread::Builder::new().name("saving".to_string()).spawn(move || work(&working)).ok();
        Self { shared, worker: Mutex::new(worker) }
    }

    /// To be called when the voices are here, and it can begin.
    pub fn voices_are_ready(&self) {
        lock(&self.shared.state).ready = true;
        self.shared.work.notify_all();
    }

    /// Whether something is still to be saved in this level of voice quality, now or when somebody
    /// carries it on.
    pub fn need(&self, level: &str) -> bool {
        let state = lock(&self.shared.state);
        let needs = |listed: &Listed| {
            listed.saving.level == level && !matches!(listed.saving.state, SavingState::Finished { .. })
        };
        state.list.iter().any(needs)
    }

    pub fn list(&self) -> Vec<contract::Saving> {
        lock(&self.shared.state).told()
    }

    /// What saving a document into `folder` would come to, in the level that speaks now. Writes
    /// nothing.
    pub fn plan(&self, id: DocumentId, folder: &Path, voice: &str) -> Result<SavingPlan, Problem> {
        let quality = &self.shared.parts.quality;
        let level = quality.using().id;
        let book = self.shared.book(id, None)?;
        let lengths = book.estimated_ms();
        let estimated_ms: u64 = lengths.iter().sum();
        let mut plan = SavingPlan {
            folder: shown(folder),
            name: book.document.title.clone(),
            chapters: lengths.len(),
            there: 0,
            replaces: None,
            voice: voice.to_string(),
            level,
            estimated_ms,
            bytes: estimated_ms * u64::from(export::BYTES_PER_SECOND) / 1000,
            takes_ms: None,
            problem: None,
        };
        let export = match Export::prepare(&book.document, &self.shared.reading(voice, level), folder) {
            Ok(export) => export,
            Err(error) => {
                if let ExportError::NameTaken { path } = &error {
                    plan.name = name_of(path);
                }
                plan.problem = Some((&failure(&error)).into());
                return Ok(plan);
            }
        };
        plan.name = name_of(&export.path());
        let missing_ms: u64 =
            export.chapters_there().zip(&lengths).filter(|(there, _)| !there).map(|(_, ms)| ms).sum();
        plan.there = export.chapters_there().filter(|there| *there).count();
        let share = quality.share(level);
        plan.takes_ms = share.map(|share| (missing_ms as f64 * share.of_time).round() as u64);
        let mut replaced =
            Replaced { files: export.outdated().len(), voices: Vec::new(), levels: Vec::new() };
        for reading in export.outdated() {
            if !replaced.voices.contains(&reading.voice) {
                replaced.voices.push(reading.voice.clone());
            }
            if let Some(level) = quality.level_of(&reading.engine)
                && !replaced.levels.contains(&level)
            {
                replaced.levels.push(level);
            }
        }
        plan.replaces = (replaced.files > 0).then_some(replaced);
        Ok(plan)
    }

    /// Puts a document at the end of the line, to be saved into `folder`. Files of it that are
    /// there in another voice or level are replaced: the window has asked. One that is under way or
    /// waits already stays as it is.
    pub fn begin(&self, id: DocumentId, folder: &Path, voice: &str) -> Result<(), Problem> {
        let is_wanted =
            |listed: &Listed| listed.saving.document == id && listed.saving.state == SavingState::Wanted;
        if lock(&self.shared.state).list.iter().any(is_wanted) {
            return Ok(());
        }
        let level = self.shared.parts.quality.using().id;
        let book = self.shared.book(id, None)?;
        let export = Export::prepare(&book.document, &self.shared.reading(voice, level), folder)
            .map_err(|error| Problem::from(&failure(&error)))?;
        let saving = Saving {
            document: id,
            title: book.document.title.clone(),
            folder: written(folder)?,
            path: written(&export.path())?,
            voice: voice.to_string(),
            level: level.to_string(),
            chapters: book.document.chapters.len(),
            done: export.chapters_there().filter(|there| *there).count(),
            state: SavingState::Wanted,
        };
        self.shared.want(saving)
    }

    /// The chapters that are whole stay, and it can be carried on.
    pub fn stop(&self, id: DocumentId) {
        let mut state = lock(&self.shared.state);
        let Some(listed) = state.find(id).filter(|listed| listed.saving.state == SavingState::Wanted) else {
            return;
        };
        listed.saving.state = SavingState::Stopped;
        listed.end();
        self.shared.note(&listed.saving);
        self.shared.say(&state);
    }

    /// Goes on with one that was stopped or has failed, after all others.
    pub fn carry_on(&self, id: DocumentId) -> Result<(), Problem> {
        let saving = {
            let mut state = lock(&self.shared.state);
            let listed = state.find(id).ok_or_else(|| not_listed(id))?;
            match listed.saving.state {
                SavingState::Wanted => return Ok(()),
                _ => Saving { state: SavingState::Wanted, ..listed.saving.clone() },
            }
        };
        self.shared.want(saving)
    }

    /// Some words are said otherwise now. What is under way begins again, and the chapters it finds
    /// to have such a word in them are made again. What was spoken already and has none is kept.
    pub fn say_anew(&self) {
        lock(&self.shared.state).list.iter_mut().for_each(Listed::end);
    }

    /// Takes it off the list. The files stay.
    pub fn dismiss(&self, id: DocumentId) {
        // One that cannot be crossed out comes back at the next start.
        let _ = self.shared.parts.shelf.note(|library| library.forget_saving(id));
        self.leave(id);
    }

    /// The document is not in the library any more, and what was noted about it has gone with it.
    pub fn leave(&self, id: DocumentId) {
        let mut state = lock(&self.shared.state);
        let Some(at) = state.list.iter().position(|listed| listed.saving.document == id) else { return };
        state.list.remove(at).end();
        self.shared.say(&state);
    }

    /// Where the files of a document are, or will be.
    pub fn path(&self, id: DocumentId) -> Option<PathBuf> {
        lock(&self.shared.state).find(id).map(|listed| PathBuf::from(&listed.saving.path))
    }

    /// To be called when the app closes. What is under way carries on at the next start.
    pub fn close(&self) {
        {
            let mut state = lock(&self.shared.state);
            state.ended = true;
            state.list.iter_mut().for_each(Listed::end);
        }
        self.shared.work.notify_all();
        if let Some(worker) = lock(&self.worker).take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Savings {
    fn drop(&mut self) {
        self.close();
    }
}

impl State {
    fn find(&mut self, id: DocumentId) -> Option<&mut Listed> {
        self.list.iter_mut().find(|listed| listed.saving.document == id)
    }

    fn told(&self) -> Vec<contract::Saving> {
        self.list.iter().map(Listed::told).collect()
    }
}

impl Listed {
    /// Has the thread leave off, if it is at this one.
    fn end(&mut self) {
        if let Some(now) = &self.now {
            now.stop.ask();
        }
    }

    fn told(&self) -> contract::Saving {
        let Saving { document, title, chapters, done, state, .. } = &self.saving;
        let state = match (state, &self.now) {
            (SavingState::Wanted, None) => contract::SavingState::Waiting,
            (SavingState::Wanted, Some(now)) => contract::SavingState::Running {
                chapter: now.chapter,
                done_ms: now.done_ms,
                whole_ms: now.whole_ms,
                left_ms: now.left_ms,
            },
            (SavingState::Stopped, _) => contract::SavingState::Stopped,
            (SavingState::Failed(failure), _) => contract::SavingState::Failed { problem: failure.into() },
            (SavingState::Finished { audio_ms }, _) => {
                contract::SavingState::Finished { audio_ms: *audio_ms }
            }
        };
        contract::Saving { id: *document, title: title.clone(), chapters: *chapters, done: *done, state }
    }
}

impl Shared {
    /// A document as the files it is to become, called `title` or what it is called now.
    fn book(&self, id: DocumentId, title: Option<&str>) -> Result<Book, Problem> {
        let (document, author) =
            self.parts.shelf.look(|library| Ok((library.document(id)?, library.entry(id)?.author)))?;
        let title = title.map_or_else(|| document.title.clone(), str::to_string);
        Ok(Book::new(document, title, author, &self.parts.own_words))
    }

    fn reading(&self, voice: &str, level: &str) -> export::Reading {
        let engine = self.parts.quality.engine_id(level);
        export::Reading { engine, voice: voice.to_string(), speed: SPEED.to_string() }
    }

    fn want(&self, saving: Saving) -> Result<(), Problem> {
        let noted = self.parts.shelf.note(|library| library.want_saving(&saving));
        // Any other error means only that the next start will not know of it.
        if let Err(error @ LibraryError::NoSuchDocument(_)) = noted {
            return Err((&error).into());
        }
        let mut state = lock(&self.state);
        state.list.retain(|listed| listed.saving.document != saving.document);
        state.list.push(Listed { saving, now: None });
        self.say(&state);
        drop(state);
        self.work.notify_all();
        Ok(())
    }

    /// If it cannot be written down, the files still tell how far it was.
    fn note(&self, saving: &Saving) {
        let _ =
            self.parts.shelf.note(|library| library.note_saving(saving.document, saving.done, &saving.state));
    }

    /// Under the lock, so that the window never hears of an older state after a newer.
    fn say(&self, state: &State) {
        (self.parts.tell)(Event::Savings(state.told()));
    }

    /// Waits until there is something to save. `None` at the end.
    fn next(&self) -> Option<Job> {
        let mut state = lock(&self.state);
        loop {
            if state.ended {
                return None;
            }
            let at = state.list.iter().position(|listed| listed.saving.state == SavingState::Wanted);
            state = match at {
                Some(at) if state.ready && self.claim(&mut state) => return self.take(&mut state, at),
                Some(_) if state.ready => match self.work.wait_timeout(state, LOOK_AGAIN) {
                    Ok((state, _)) => state,
                    Err(poisoned) => poisoned.into_inner().0,
                },
                _ => {
                    // Another copy of the app may go on with what it was asked for.
                    state.claimed = None;
                    self.work.wait(state).unwrap_or_else(PoisonError::into_inner)
                }
            };
        }
    }

    fn take(&self, state: &mut State, at: usize) -> Option<Job> {
        state.jobs += 1;
        let number = state.jobs;
        let listed = state.list.get_mut(at)?;
        let stop = Arc::<Stop>::default();
        let chapter = listed.saving.done.min(listed.saving.chapters.saturating_sub(1));
        listed.now =
            Some(Now { job: number, stop: stop.clone(), chapter, done_ms: 0, whole_ms: 0, left_ms: None });
        let job = Job { number, saving: listed.saving.clone(), stop };
        self.say(state);
        Some(job)
    }

    /// Whether this copy of the app is the one that saves now.
    fn claim(&self, state: &mut State) -> bool {
        if state.claimed.is_some() {
            return true;
        }
        if let Some(folder) = self.parts.claim.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        // Where there are no locks, or no place for the file, it is taken for the only one.
        // Open for writing: Windows locks no file that is only read or added to.
        let mut options = File::options();
        options.create(true).truncate(false).write(true);
        let Ok(file) = options.open(&self.parts.claim) else { return true };
        if let Err(TryLockError::WouldBlock) = file.try_lock() {
            return false;
        }
        state.claimed = Some(file);
        true
    }

    /// Writes the files that are not there yet.
    fn save(&self, job: &Job) -> Result<export::Finished, Ended> {
        let saving = &job.saving;
        let book = self.book(saving.document, Some(&saving.title)).map_err(|problem| {
            Ended::Failed(SavingFailure { kind: SavingFailureKind::Other, detail: problem.detail })
        })?;
        let export = Export::prepare(
            &book.document,
            &self.reading(&saving.voice, &saving.level),
            Path::new(&saving.folder),
        )?;
        let lengths = book.estimated_ms();
        let there: Vec<bool> = export.chapters_there().collect();
        let whole_ms: u64 = lengths.iter().sum();
        let there_ms: u64 = lengths.iter().zip(&there).filter(|(_, there)| **there).map(|(ms, _)| ms).sum();
        let done_before = there.iter().filter(|there| **there).count();

        // The one it was begun in, whichever is listened to by now. It is open for as long as this
        // takes, beside that one if it is another.
        let engine = self.parts.quality.engine(&saving.level).map_err(|error| {
            Ended::Failed(SavingFailure { kind: SavingFailureKind::Other, detail: error.to_string() })
        })?;
        let engine = Arc::new(Patient::new(engine, self.parts.turns.clone()));
        let speaker = Speaker::new(Keeping::new(engine, self.parts.store.get()), &saving.voice, &job.stop);
        let mut begun = 0;
        let mut told: Option<(usize, Instant)> = None;
        let finished = export.run(|chapter| book.sound(chapter, &speaker), &mut |progress| {
            if job.stop.is_asked() {
                return Go::Stop;
            }
            let is_new = told.is_none_or(|(chapter, _)| chapter != progress.chapter);
            begun += usize::from(is_new);
            if is_new || told.is_some_and(|(_, at)| at.elapsed() >= PROGRESS_EVERY) {
                told = Some((progress.chapter, Instant::now()));
                let done_ms = (there_ms + speaker.spoken_ms()).min(whole_ms);
                let left_ms = speaker.time_for(whole_ms - done_ms);
                self.progress(job.number, done_before + begun - 1, |now| {
                    (now.chapter, now.done_ms, now.whole_ms, now.left_ms) =
                        (progress.chapter, done_ms, whole_ms, left_ms);
                });
            }
            Go::On
        })?;
        Ok(finished)
    }

    /// `done` chapters are whole.
    fn progress(&self, job: u64, done: usize, change: impl FnOnce(&mut Now)) {
        let mut state = lock(&self.state);
        let Some(listed) = state.of_job(job) else { return };
        if let Some(now) = &mut listed.now {
            change(now);
        }
        if listed.saving.done != done {
            listed.saving.done = done;
            self.note(&listed.saving);
        }
        self.say(&state);
    }

    fn ended(&self, job: u64, result: Result<export::Finished, Ended>) {
        let mut state = lock(&self.state);
        // Another saving of the same document may have taken its place.
        let Some(listed) = state.of_job(job) else { return };
        listed.now = None;
        let saving = &mut listed.saving;
        match result {
            Ok(finished) => {
                saving.done = saving.chapters;
                let audio_ms = u64::try_from(finished.audio.as_millis()).unwrap_or(u64::MAX);
                saving.state = SavingState::Finished { audio_ms };
            }
            Err(Ended::Failed(failure)) if saving.state == SavingState::Wanted => {
                saving.state = SavingState::Failed(failure);
            }
            // Whoever stopped it has said already what is to become of it.
            Err(_) => {}
        }
        self.note(&listed.saving);
        self.say(&state);
    }
}

impl State {
    fn of_job(&mut self, job: u64) -> Option<&mut Listed> {
        self.list.iter_mut().find(|listed| listed.now.as_ref().is_some_and(|now| now.job == job))
    }
}

fn work(shared: &Shared) {
    while let Some(job) = shared.next() {
        // Whatever goes wrong over one document, the next one is still saved.
        let result = catch_unwind(AssertUnwindSafe(|| shared.save(&job))).unwrap_or_else(|_| {
            let detail = "saving it was given up".to_string();
            Err(Ended::Failed(SavingFailure { kind: SavingFailureKind::Other, detail }))
        });
        shared.ended(job.number, result);
        // It may have had an engine of its own.
        memory::give_back();
    }
}

impl From<ExportError> for Ended {
    fn from(error: ExportError) -> Self {
        match error {
            ExportError::Stopped => Self::Stopped,
            error => Self::Failed(failure(&error)),
        }
    }
}

/// What an error means to the person who waits for the files: whether to look after the disk, or
/// for another folder.
fn kind_of(error: &ExportError) -> SavingFailureKind {
    match error {
        ExportError::NoSpace { .. } => SavingFailureKind::NoSpace,
        ExportError::NameTaken { .. } => SavingFailureKind::NameTaken,
        ExportError::CannotWrite { source, .. } => match source.kind() {
            ErrorKind::PermissionDenied
            | ErrorKind::ReadOnlyFilesystem
            | ErrorKind::InvalidFilename
            | ErrorKind::InvalidInput
            | ErrorKind::Unsupported => SavingFailureKind::FolderLocked,
            // It is not there, or the disk under it has gone in the middle of a file, for which
            // every system has other words.
            _ => SavingFailureKind::FolderGone,
        },
        ExportError::Speech(source) => match source.downcast_ref() {
            Some(SpeechError::Unavailable { lacks: Lacks::Card, .. }) => SavingFailureKind::NoCard,
            Some(SpeechError::Unavailable { lacks: Lacks::CardMemory, .. }) => SavingFailureKind::CardBusy,
            Some(SpeechError::Unavailable { lacks: Lacks::Program, .. }) => SavingFailureKind::CardTrouble,
            _ => SavingFailureKind::Other,
        },
        ExportError::Stopped | ExportError::Encoder(_) | ExportError::NoChapters | ExportError::NoMp3 => {
            SavingFailureKind::Other
        }
    }
}

fn failure(error: &ExportError) -> SavingFailure {
    SavingFailure { kind: kind_of(error), detail: error.to_string() }
}

/// The library keeps a path as text. One that is none is as good as one that cannot be used.
fn written(path: &Path) -> Result<String, Problem> {
    path.to_str().map(str::to_string).ok_or_else(|| {
        let detail = format!("{} is not text", path.display());
        (&SavingFailure { kind: SavingFailureKind::FolderLocked, detail }).into()
    })
}

fn shown(folder: &Path) -> Folder {
    Folder { name: name_of(folder), path: folder.display().to_string() }
}

/// The last part of a path, or all of it where it has no parts: a whole disk.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

fn not_listed(id: DocumentId) -> Problem {
    Problem::other(format!("nothing is known of saving document {id}"))
}
