//! The form of the file, and how an older one is brought up to it.

use rusqlite::{Connection, TransactionBehavior};

use crate::LibraryError;

/// Step N takes a file from version N to version N + 1, and an empty file is version 0. A
/// step that has been released is never changed: a new form of the file is a new step.
pub(crate) const STEPS: &[&str] = &[
    // `estimated_ms` stands before `text` because SQLite reads a row from its start: the
    // list then never has to go through a book to know its length.
    "CREATE TABLE document (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        title          TEXT    NOT NULL,
        kind           TEXT    NOT NULL,
        source         TEXT,
        author         TEXT,
        origin         TEXT,
        state          TEXT    NOT NULL,
        problem        TEXT,
        problem_detail TEXT,
        added_at       INTEGER NOT NULL,
        opened_at      INTEGER,
        turn           INTEGER NOT NULL,
        finished       INTEGER NOT NULL DEFAULT 0,
        place_chapter  INTEGER,
        place_sentence INTEGER,
        place_offset   INTEGER,
        place_ms       INTEGER
    ) STRICT;
    CREATE TABLE chapter (
        document     INTEGER NOT NULL REFERENCES document (id) ON DELETE CASCADE,
        number       INTEGER NOT NULL,
        title        TEXT,
        estimated_ms INTEGER NOT NULL,
        text         TEXT    NOT NULL,
        PRIMARY KEY (document, number)
    ) STRICT;",
];

/// Makes the file fit for use, or says why it is not. Until the version has been looked at,
/// nothing is written: a file of a newer version stays as it is, to the byte.
pub(crate) fn prepare(connection: &mut Connection, steps: &[&str]) -> Result<(), LibraryError> {
    let known = steps.len();
    let found = version(connection)?;
    if found > known {
        return Err(LibraryError::Newer { found, known });
    }
    if found > 0 {
        look_for_damage(connection)?;
    }
    // A saved place is one small write for every sentence. With these two it does not wait
    // for the disk each time, and a crash or a power cut can lose the last ones but cannot
    // damage the file. In memory the first is refused, with an answer and not an error.
    connection.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    if found < known {
        migrate(connection, steps)?;
    }
    Ok(())
}

fn version(connection: &Connection) -> rusqlite::Result<usize> {
    connection.pragma_query_one(None, "user_version")
}

fn look_for_damage(connection: &Connection) -> Result<(), LibraryError> {
    let found: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if found == "ok" { Ok(()) } else { Err(LibraryError::Damaged(found)) }
}

/// All steps or none. The version is read again inside, where a second copy of the app that
/// was started at the same moment cannot change it.
fn migrate(connection: &mut Connection, steps: &[&str]) -> Result<(), LibraryError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let from = version(&transaction)?;
    for step in steps.iter().skip(from) {
        transaction.execute_batch(step)?;
    }
    transaction.pragma_update(None, "user_version", steps.len().max(from))?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(connection: &Connection) -> Vec<String> {
        let mut statement = connection.prepare("SELECT title FROM document ORDER BY id").unwrap();
        statement.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect()
    }

    fn add(connection: &Connection, title: &str) {
        connection
            .execute(
                "INSERT INTO document (title, kind, state, added_at, turn) VALUES (?, 'pasted', 'ready', 0, 0)",
                [title],
            )
            .unwrap();
    }

    #[test]
    fn a_file_of_an_older_version_is_brought_up_to_date_with_what_is_in_it() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, STEPS).unwrap();
        add(&connection, "kept");

        let mut steps = STEPS.to_vec();
        steps.push("ALTER TABLE document ADD COLUMN colour TEXT NOT NULL DEFAULT 'blue'");
        steps.push("UPDATE document SET colour = 'green' WHERE title = 'kept'");
        prepare(&mut connection, &steps).unwrap();
        assert_eq!(version(&connection).unwrap(), steps.len());
        assert_eq!(titles(&connection), ["kept"]);
        let colour: String =
            connection.query_row("SELECT colour FROM document", [], |row| row.get(0)).unwrap();
        assert_eq!(colour, "green");

        prepare(&mut connection, &steps).unwrap();
        assert_eq!(version(&connection).unwrap(), steps.len(), "a step is taken once");
    }

    #[test]
    fn a_step_that_fails_leaves_the_file_as_it_was() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, STEPS).unwrap();
        add(&connection, "kept");
        let mut steps = STEPS.to_vec();
        steps.push("DELETE FROM document");
        steps.push("ALTER TABLE nothing ADD COLUMN colour TEXT");
        assert!(matches!(prepare(&mut connection, &steps), Err(LibraryError::Database(_))));
        assert_eq!(version(&connection).unwrap(), STEPS.len());
        assert_eq!(titles(&connection), ["kept"]);
    }
}
