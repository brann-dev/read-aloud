//! What a person has added to listen to, and how far they are in it, kept between runs in
//! one SQLite file.
//!
//! A document is one or more chapters of plain text, and which of their paragraphs are
//! headings. How a text is cut into sentences is
//! not kept: the place the listener is at is kept so that it is found again when a later
//! version of the app cuts them otherwise ([`Place`]).
//!
//! Beside the documents it keeps the words that the person has said how to say ([`OwnWord`]).
//!
//! A file or a page is in the list from the moment it is added, before it has been read:
//! [`Library::add_reading`], then [`Library::fill`] or [`Library::fail`].

#[macro_use]
mod document;
mod own_word;
mod saving;
mod schema;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, Transaction, params};

pub use document::{
    Arrival, Chapter, Contents, Device, Document, DocumentId, Entry, Failure, FailureKind, Kind, Origin,
    Place, Progress, State,
};
pub use own_word::OwnWord;
pub use saving::{Saving, SavingFailure, SavingFailureKind, SavingState};

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error(
        "the library was written by a newer version of the app (version {found}; this one knows {known})"
    )]
    Newer { found: usize, known: usize },
    #[error("the library is damaged: {0}")]
    Damaged(String),
    #[error("the folder for the library could not be made at {path}: {source}")]
    Folder { path: PathBuf, source: std::io::Error },
    #[error("the damaged library at {path} could not be moved aside: {source}")]
    SetAside { path: PathBuf, source: std::io::Error },
    #[error("there is no document {0} in the library")]
    NoSuchDocument(DocumentId),
    #[error("document {0} has not been read in, and cannot be opened")]
    NotReady(DocumentId),
    #[error("document {0} has been read in already")]
    AlreadyReady(DocumentId),
    #[error("document {0} was given no chapters")]
    NoChapters(DocumentId),
    #[error("the library: {0}")]
    Database(rusqlite::Error),
}

impl From<rusqlite::Error> for LibraryError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Damaged(error.to_string()),
            _ => Self::Database(error),
        }
    }
}

/// A library that was opened from its file.
#[derive(Debug)]
pub struct Opened {
    pub library: Library,
    /// The file was damaged. It is kept here, and `library` is a new one.
    pub set_aside: Option<PathBuf>,
}

#[derive(Debug)]
pub struct Library {
    connection: Connection,
}

impl Library {
    /// Opens the file, or makes it. One of a newer version is refused and not touched; a
    /// damaged one is moved aside, never deleted, and a new one started in its place.
    ///
    /// What was still being read in when the app was last closed was cut off, and is marked
    /// as failed.
    pub fn open(path: &Path) -> Result<Opened, LibraryError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|source| LibraryError::Folder { path: folder.to_path_buf(), source })?;
        }
        match Self::from_connection(Connection::open(path)?) {
            Err(LibraryError::Damaged(_)) => {
                let kept = set_aside(path)?;
                Ok(Opened { library: Self::from_connection(Connection::open(path)?)?, set_aside: Some(kept) })
            }
            opened => Ok(Opened { library: opened?, set_aside: None }),
        }
    }

    /// A library that is gone when it is dropped.
    pub fn in_memory() -> Result<Self, LibraryError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(mut connection: Connection) -> Result<Self, LibraryError> {
        schema::prepare(&mut connection, schema::STEPS)?;
        connection.execute(
            "UPDATE document SET state = 'failed', problem = ?, problem_detail = ? WHERE state = 'reading'",
            params![FailureKind::Other, "the app was closed while it was being read in"],
        )?;
        Ok(Self { connection })
    }

    /// The most recently opened or added first.
    pub fn entries(&self) -> Result<Vec<Entry>, LibraryError> {
        let mut statement = self.connection.prepare(&format!("{ENTRIES} ORDER BY turn DESC"))?;
        let entries = statement.query_map([], read_entry)?.collect::<Result<_, _>>()?;
        Ok(entries)
    }

    pub fn entry(&self, id: DocumentId) -> Result<Entry, LibraryError> {
        self.connection
            .query_row(&format!("{ENTRIES} WHERE id = ?"), [id], read_entry)
            .optional()?
            .ok_or(LibraryError::NoSuchDocument(id))
    }

    /// Adds a document that is there already, whole.
    pub fn add(&mut self, arrival: &Arrival, contents: &Contents) -> Result<Entry, LibraryError> {
        let transaction = self.connection.transaction()?;
        let id = insert(&transaction, arrival)?;
        write_contents(&transaction, id, contents)?;
        transaction.commit()?;
        self.entry(id)
    }

    /// Adds a document that is still to be read in: it is in the list, and cannot be opened.
    pub fn add_reading(&mut self, arrival: &Arrival) -> Result<Entry, LibraryError> {
        let transaction = self.connection.transaction()?;
        let id = insert(&transaction, arrival)?;
        transaction.commit()?;
        self.entry(id)
    }

    /// Gives a document that was being read in, or had failed, what was found in it. It is
    /// ready then.
    pub fn fill(&mut self, id: DocumentId, contents: &Contents) -> Result<Entry, LibraryError> {
        self.require_unready(id)?;
        let transaction = self.connection.transaction()?;
        write_contents(&transaction, id, contents)?;
        transaction.commit()?;
        self.entry(id)
    }

    /// Notes that a document could not be read in, and why.
    pub fn fail(&mut self, id: DocumentId, failure: &Failure) -> Result<Entry, LibraryError> {
        self.require_unready(id)?;
        self.connection.execute(
            "UPDATE document SET state = 'failed', problem = ?, problem_detail = ? WHERE id = ?",
            params![failure.kind, failure.detail, id],
        )?;
        self.entry(id)
    }

    /// Marks a document that failed as being read in once more.
    pub fn read_again(&mut self, id: DocumentId) -> Result<Entry, LibraryError> {
        self.require_unready(id)?;
        self.connection.execute(
            "UPDATE document SET state = 'reading', problem = NULL, problem_detail = NULL WHERE id = ?",
            [id],
        )?;
        self.entry(id)
    }

    /// Where to get a document again. `None` for one that was pasted.
    pub fn origin(&self, id: DocumentId) -> Result<Option<Origin>, LibraryError> {
        self.connection
            .query_row("SELECT origin, origin_device FROM document WHERE id = ?", [id], |row| {
                let device = row.get(1)?;
                Ok(row.get::<_, Option<String>>(0)?.map(|address| Origin { address, device }))
            })
            .optional()?
            .ok_or(LibraryError::NoSuchDocument(id))
    }

    /// The document with its text. Only one that is ready has any.
    pub fn document(&self, id: DocumentId) -> Result<Document, LibraryError> {
        let (title, state, place) = self
            .connection
            .query_row(
                "SELECT title, state, place_chapter, place_sentence, place_offset, place_ms
                 FROM document WHERE id = ?",
                [id],
                |row| Ok((row.get(0)?, row.get::<_, String>(1)?, read_place(row)?)),
            )
            .optional()?
            .ok_or(LibraryError::NoSuchDocument(id))?;
        if state != "ready" {
            return Err(LibraryError::NotReady(id));
        }
        let mut statement = self
            .connection
            .prepare("SELECT title, estimated_ms, text FROM chapter WHERE document = ? ORDER BY number")?;
        let mut chapters: Vec<Chapter> = statement
            .query_map([id], |row| {
                let (title, estimated_ms, text) = (row.get(0)?, row.get(1)?, row.get(2)?);
                Ok(Chapter { title, text, headings: Vec::new(), estimated_ms })
            })?
            .collect::<Result<_, _>>()?;
        let mut statement = self.connection.prepare(
            "SELECT chapter, paragraph FROM heading WHERE document = ? ORDER BY chapter, paragraph",
        )?;
        let mut headings = statement.query([id])?;
        while let Some(heading) = headings.next()? {
            // They were numbered from 0 as they were written, without a gap.
            if let Some(chapter) = chapters.get_mut(heading.get::<_, usize>(0)?) {
                chapter.headings.push(heading.get(1)?);
            }
        }
        Ok(Document { id, title, chapters, place })
    }

    /// Notes that a document was opened to be read: it is the first in the list now.
    pub fn note_opened(&mut self, id: DocumentId) -> Result<(), LibraryError> {
        let changed = self.connection.execute(
            "UPDATE document SET opened_at = ?, turn = (SELECT MAX(turn) + 1 FROM document) WHERE id = ?",
            params![now_ms(), id],
        )?;
        found(id, changed)
    }

    /// Notes how long each chapter is guessed to be now, where that is not what stands beside it.
    pub fn note_lengths(&mut self, id: DocumentId, estimated_ms: &[u32]) -> Result<(), LibraryError> {
        let transaction = self.connection.transaction()?;
        {
            let mut note = transaction.prepare(
                "UPDATE chapter SET estimated_ms = ?1
                 WHERE document = ?2 AND number = ?3 AND estimated_ms <> ?1",
            )?;
            for (number, length) in estimated_ms.iter().enumerate() {
                note.execute(params![length, id, number])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// The document that was opened last, of those that are still there.
    pub fn last_opened(&self) -> Result<Option<DocumentId>, LibraryError> {
        let id = self
            .connection
            .query_row(
                "SELECT id FROM document WHERE opened_at IS NOT NULL ORDER BY turn DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(id)
    }

    pub fn rename(&mut self, id: DocumentId, title: &str) -> Result<(), LibraryError> {
        found(id, self.connection.execute("UPDATE document SET title = ? WHERE id = ?", params![title, id])?)
    }

    /// Takes the document out, with its text.
    pub fn remove(&mut self, id: DocumentId) -> Result<(), LibraryError> {
        found(id, self.connection.execute("DELETE FROM document WHERE id = ?", [id])?)
    }

    /// Notes where the listener is. A document that was finished is being heard again then.
    pub fn save_place(&mut self, id: DocumentId, place: &Place) -> Result<(), LibraryError> {
        let changed = self.connection.execute(
            "UPDATE document SET finished = 0,
                 place_chapter = ?, place_sentence = ?, place_offset = ?, place_ms = ?
             WHERE id = ?",
            params![place.chapter, place.sentence, place.offset, place.before_ms, id],
        )?;
        found(id, changed)
    }

    /// Notes that the document has been heard to its end.
    pub fn finish(&mut self, id: DocumentId) -> Result<(), LibraryError> {
        let changed = self.connection.execute(
            "UPDATE document SET finished = 1,
                 place_chapter = NULL, place_sentence = NULL, place_offset = NULL, place_ms = NULL
             WHERE id = ?",
            [id],
        )?;
        found(id, changed)
    }

    fn require_unready(&self, id: DocumentId) -> Result<(), LibraryError> {
        match self.entry(id)?.state {
            State::Ready { .. } => Err(LibraryError::AlreadyReady(id)),
            State::Reading | State::Failed(_) => Ok(()),
        }
    }
}

/// An error unless a row was changed: every change here is of one document by its number.
fn found(id: DocumentId, changed: usize) -> Result<(), LibraryError> {
    if changed == 0 { Err(LibraryError::NoSuchDocument(id)) } else { Ok(()) }
}

/// `turn` orders the list, and not the times: a computer's clock can be set back.
fn insert(transaction: &Transaction<'_>, arrival: &Arrival) -> Result<DocumentId, LibraryError> {
    transaction.execute(
        "INSERT INTO document (title, kind, source, origin, origin_device, state, added_at, turn)
         VALUES (?, ?, ?, ?, ?, 'reading', ?, (SELECT COALESCE(MAX(turn), 0) + 1 FROM document))",
        params![
            arrival.title,
            arrival.kind,
            arrival.source,
            arrival.origin.as_ref().map(|origin| &origin.address),
            arrival.origin.as_ref().map_or(Device::Computer, |origin| origin.device),
            now_ms()
        ],
    )?;
    Ok(transaction.last_insert_rowid())
}

fn write_contents(
    transaction: &Transaction<'_>,
    id: DocumentId,
    contents: &Contents,
) -> Result<(), LibraryError> {
    if contents.chapters.is_empty() {
        return Err(LibraryError::NoChapters(id));
    }
    let mut add_chapter = transaction.prepare(
        "INSERT INTO chapter (document, number, title, estimated_ms, text) VALUES (?, ?, ?, ?, ?)",
    )?;
    let mut add_heading =
        transaction.prepare("INSERT INTO heading (document, chapter, paragraph) VALUES (?, ?, ?)")?;
    for (number, chapter) in contents.chapters.iter().enumerate() {
        add_chapter.execute(params![id, number, chapter.title, chapter.estimated_ms, chapter.text])?;
        for paragraph in &chapter.headings {
            add_heading.execute(params![id, number, paragraph])?;
        }
    }
    let changed = transaction.execute(
        "UPDATE document SET state = 'ready', problem = NULL, problem_detail = NULL,
             title = COALESCE(?, title), kind = COALESCE(?, kind), source = COALESCE(?, source), author = ?
         WHERE id = ?",
        params![contents.title, contents.kind, contents.source, contents.author, id],
    )?;
    found(id, changed)
}

const ENTRIES: &str = "SELECT id, title, kind, source, author, added_at, state, problem, problem_detail,
        finished, place_chapter, place_ms,
        (SELECT COUNT(*) FROM chapter WHERE document = document.id) AS chapters,
        (SELECT COALESCE(SUM(estimated_ms), 0) FROM chapter WHERE document = document.id) AS whole_ms,
        (SELECT COALESCE(SUM(estimated_ms), 0) FROM chapter
             WHERE document = document.id AND number < place_chapter) AS behind_ms
    FROM document";

fn read_entry(row: &Row<'_>) -> rusqlite::Result<Entry> {
    let state = match row.get::<_, String>("state")?.as_str() {
        "ready" => State::Ready { estimated_ms: row.get("whole_ms")?, progress: read_progress(row)? },
        "failed" => State::Failed(Failure {
            kind: row.get::<_, Option<FailureKind>>("problem")?.unwrap_or(FailureKind::Other),
            detail: row.get::<_, Option<String>>("problem_detail")?.unwrap_or_default(),
        }),
        _ => State::Reading,
    };
    Ok(Entry {
        id: row.get("id")?,
        title: row.get("title")?,
        kind: row.get("kind")?,
        source: row.get("source")?,
        author: row.get("author")?,
        added_at: row.get("added_at")?,
        state,
    })
}

fn read_progress(row: &Row<'_>) -> rusqlite::Result<Progress> {
    if row.get("finished")? {
        return Ok(Progress::Finished);
    }
    let Some(chapter) = row.get("place_chapter")? else { return Ok(Progress::NotStarted) };
    let heard_ms = row.get::<_, u64>("behind_ms")? + row.get::<_, Option<u64>>("place_ms")?.unwrap_or(0);
    Ok(Progress::Started {
        left_ms: row.get::<_, u64>("whole_ms")?.saturating_sub(heard_ms),
        chapter,
        chapters: row.get("chapters")?,
    })
}

fn read_place(row: &Row<'_>) -> rusqlite::Result<Option<Place>> {
    let Some(chapter) = row.get("place_chapter")? else { return Ok(None) };
    Ok(Some(Place {
        chapter,
        sentence: row.get("place_sentence")?,
        offset: row.get("place_offset")?,
        before_ms: row.get("place_ms")?,
    }))
}

/// Moves the file to the first free name beside it: `library-damaged-1.sqlite`, and so on.
/// SQLite's two files next to it go along: they belong to it, and would spoil a new one.
fn set_aside(path: &Path) -> Result<PathBuf, LibraryError> {
    let failed = |source| LibraryError::SetAside { path: path.to_path_buf(), source };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    let mut number = 1;
    let kept = loop {
        let name = path.with_file_name(format!("{stem}-damaged-{number}.{extension}"));
        if !name.try_exists().map_err(failed)? {
            break name;
        }
        number += 1;
    };
    for ending in ["", "-wal", "-shm"] {
        match std::fs::rename(with_ending(path, ending), with_ending(&kept, ending)) {
            Err(error) if ending.is_empty() || error.kind() != std::io::ErrorKind::NotFound => {
                return Err(failed(error));
            }
            _ => {}
        }
    }
    Ok(kept)
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(ending);
    PathBuf::from(name)
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}
