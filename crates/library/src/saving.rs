//! What is kept of a document that is being saved as files: enough to carry on with it after the
//! app was closed. What there is of it by now, the files themselves tell.

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Row, params};

use crate::{DocumentId, Library, LibraryError, found};

words! {
    /// Why a document could not be saved. The table in docs/ux/flows.md, section 5, has most of
    /// them.
    SavingFailureKind {
        /// The disk is full.
        NoSpace = "no-space",
        /// The folder cannot be reached.
        FolderGone = "folder-gone",
        /// Nothing can be written in the folder.
        FolderLocked = "folder-locked",
        /// Something else has the name of the file or the folder that was to be made.
        NameTaken = "name-taken",
        /// The voices need a graphics card, and there is none that they can use.
        NoCard = "no-card",
        /// Other programs have too much of the card's memory.
        CardBusy = "card-busy",
        /// The card cannot be used for another reason.
        CardTrouble = "card-trouble",
        Other = "other",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavingFailure {
    pub kind: SavingFailureKind,
    /// For a report, not for the screen.
    pub detail: String,
}

/// A document that is to be saved as files, or was. There is one for each at most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saving {
    pub document: DocumentId,
    /// What the document was called when this was asked for. The files are named after it, and
    /// are found again by it, also when the document has another title by now.
    pub title: String,
    /// The folder that was chosen.
    pub folder: String,
    /// What is made in it: a file, or a folder with one for each chapter.
    pub path: String,
    /// It stays the same, whatever voice is chosen meanwhile.
    pub voice: String,
    /// The level of voice quality, by its id. It stays the same as the voice does.
    pub level: String,
    /// How many files it becomes, and how many of them are whole.
    pub chapters: usize,
    pub done: usize,
    pub state: SavingState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavingState {
    /// It is under way or waits for its turn. After the app was closed it carries on.
    Wanted,
    /// A person has stopped it. It stays so until they carry it on.
    Stopped,
    Failed(SavingFailure),
    Finished {
        /// How long the whole of it plays.
        audio_ms: u64,
    },
}

impl SavingState {
    fn name(&self) -> &'static str {
        match self {
            Self::Wanted => "wanted",
            Self::Stopped => "stopped",
            Self::Failed(_) => "failed",
            Self::Finished { .. } => "finished",
        }
    }
}

impl Library {
    /// In the order they were asked for.
    pub fn savings(&self) -> Result<Vec<Saving>, LibraryError> {
        let mut statement = self.connection.prepare("SELECT * FROM saving ORDER BY turn")?;
        let savings = statement.query_map([], read_saving)?.collect::<Result<_, _>>()?;
        Ok(savings)
    }

    /// Notes that a document is wanted as files, after all others, whatever `state` says, and
    /// forgets what was noted about saving it before.
    pub fn want_saving(&mut self, saving: &Saving) -> Result<(), LibraryError> {
        self.entry(saving.document)?;
        self.connection.execute(
            "INSERT OR REPLACE INTO saving (document, title, folder, path, voice, level, chapters, done, state,
                 turn)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'wanted', (SELECT COALESCE(MAX(turn), 0) + 1 FROM saving))",
            params![
                saving.document,
                saving.title,
                saving.folder,
                saving.path,
                saving.voice,
                saving.level,
                saving.chapters,
                saving.done
            ],
        )?;
        Ok(())
    }

    /// Notes how far it is.
    pub fn note_saving(
        &mut self,
        document: DocumentId,
        done: usize,
        state: &SavingState,
    ) -> Result<(), LibraryError> {
        let failure = if let SavingState::Failed(failure) = state { Some(failure) } else { None };
        let audio_ms = if let SavingState::Finished { audio_ms } = state { Some(audio_ms) } else { None };
        let changed = self.connection.execute(
            "UPDATE saving SET done = ?, state = ?, problem = ?, problem_detail = ?, audio_ms = ?
             WHERE document = ?",
            params![
                done,
                state.name(),
                failure.map(|failure| failure.kind),
                failure.map(|failure| &failure.detail),
                audio_ms,
                document
            ],
        )?;
        found(document, changed)
    }

    /// One that is not there is forgotten already. The files stay as they are.
    pub fn forget_saving(&mut self, document: DocumentId) -> Result<(), LibraryError> {
        self.connection.execute("DELETE FROM saving WHERE document = ?", [document])?;
        Ok(())
    }
}

fn read_saving(row: &Row<'_>) -> rusqlite::Result<Saving> {
    let state = match row.get::<_, String>("state")?.as_str() {
        "wanted" => SavingState::Wanted,
        "finished" => {
            SavingState::Finished { audio_ms: row.get::<_, Option<u64>>("audio_ms")?.unwrap_or_default() }
        }
        "failed" => SavingState::Failed(SavingFailure {
            kind: row.get::<_, Option<SavingFailureKind>>("problem")?.unwrap_or(SavingFailureKind::Other),
            detail: row.get::<_, Option<String>>("problem_detail")?.unwrap_or_default(),
        }),
        _ => SavingState::Stopped,
    };
    Ok(Saving {
        document: row.get("document")?,
        title: row.get("title")?,
        folder: row.get("folder")?,
        path: row.get("path")?,
        voice: row.get("voice")?,
        level: row.get("level")?,
        chapters: row.get("chapters")?,
        done: row.get("done")?,
        state,
    })
}
