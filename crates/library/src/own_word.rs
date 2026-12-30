//! Words that the person has said how to say. They are here, and not among the settings, because
//! they were typed one by one and nothing brings them back: a settings file that cannot be read
//! gives way to a new one, and a version of the app that does not know them would drop them when it
//! writes its own.

use rusqlite::params;

use crate::{Library, LibraryError};

/// A word or a name, and how it is said, both as they were typed. There is one for each way of
/// writing it at most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnWord {
    pub word: String,
    pub said: String,
}

impl Library {
    /// By the alphabet, whether or not they are written with a capital.
    pub fn own_words(&self) -> Result<Vec<OwnWord>, LibraryError> {
        let mut statement =
            self.connection.prepare("SELECT word, said FROM own_word ORDER BY word COLLATE NOCASE, word")?;
        let read = |row: &rusqlite::Row<'_>| Ok(OwnWord { word: row.get("word")?, said: row.get("said")? });
        let words = statement.query_map([], read)?.collect::<Result<_, _>>()?;
        Ok(words)
    }

    /// Notes how a word is said. A word that is in the list already is said so from now on, and
    /// `instead_of` is one that goes: the same word before somebody has written it otherwise.
    pub fn note_own_word(&mut self, own: &OwnWord, instead_of: Option<&str>) -> Result<(), LibraryError> {
        let transaction = self.connection.transaction()?;
        if let Some(before) = instead_of {
            transaction.execute("DELETE FROM own_word WHERE word = ?", [before])?;
        }
        transaction.execute(
            "INSERT OR REPLACE INTO own_word (word, said) VALUES (?, ?)",
            params![own.word, own.said],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// One that is not there is forgotten already.
    pub fn forget_own_word(&mut self, word: &str) -> Result<(), LibraryError> {
        self.connection.execute("DELETE FROM own_word WHERE word = ?", [word])?;
        Ok(())
    }
}
