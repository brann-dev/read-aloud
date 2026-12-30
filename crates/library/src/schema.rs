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
    // Which paragraphs of a chapter are headings.
    "CREATE TABLE heading (
        document  INTEGER NOT NULL,
        chapter   INTEGER NOT NULL,
        paragraph INTEGER NOT NULL,
        PRIMARY KEY (document, chapter, paragraph),
        FOREIGN KEY (document, chapter) REFERENCES chapter (document, number) ON DELETE CASCADE
    ) STRICT, WITHOUT ROWID;",
    // Which device the link in `origin` came from. Before there were phones, all were the
    // computer's.
    "ALTER TABLE document ADD COLUMN origin_device TEXT NOT NULL DEFAULT 'computer';",
    // The documents that are being saved as files.
    "CREATE TABLE saving (
        document       INTEGER PRIMARY KEY REFERENCES document (id) ON DELETE CASCADE,
        title          TEXT    NOT NULL,
        folder         TEXT    NOT NULL,
        path           TEXT    NOT NULL,
        voice          TEXT    NOT NULL,
        chapters       INTEGER NOT NULL,
        done           INTEGER NOT NULL,
        state          TEXT    NOT NULL,
        problem        TEXT,
        problem_detail TEXT,
        audio_ms       INTEGER,
        turn           INTEGER NOT NULL
    ) STRICT;",
    // Words of the person's own, and how they are said, as both were typed.
    "CREATE TABLE own_word (
        word TEXT NOT NULL PRIMARY KEY,
        said TEXT NOT NULL
    ) STRICT, WITHOUT ROWID;",
    // The level of voice quality that a document is saved in. Before there were several, it was
    // the one that every install has.
    "ALTER TABLE saving ADD COLUMN level TEXT NOT NULL DEFAULT 'standard';",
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
    use crate::{Device, Kind, Library, Origin, Place, Progress, State};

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
    fn a_library_from_before_headings_were_kept_opens_with_all_that_is_in_it() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, &STEPS[..1]).unwrap();
        connection
            .execute_batch(
                "INSERT INTO document (id, title, kind, source, author, state, added_at, opened_at, turn,
                     place_chapter, place_sentence, place_offset, place_ms)
                 VALUES (7, 'Book', 'epub', 'book.epub', 'A. Writer', 'ready', 5, 6, 1, 1, 1, 7, 400);
                 INSERT INTO chapter (document, number, title, estimated_ms, text)
                 VALUES (7, 0, 'One', 1000, 'One' || char(10, 10) || 'First.'), (7, 1, NULL, 900, 'Second. Third.');",
            )
            .unwrap();

        let library = Library::from_connection(connection).unwrap();
        let entry = library.entry(7).unwrap();
        assert_eq!((entry.title.as_str(), entry.kind, entry.added_at), ("Book", Kind::Epub, 5));
        let progress = Progress::Started { left_ms: 500, chapter: 1, chapters: 2 };
        assert_eq!(entry.state, State::Ready { estimated_ms: 1900, progress });
        assert_eq!(library.last_opened().unwrap(), Some(7));

        let document = library.document(7).unwrap();
        assert_eq!(document.place, Some(Place { chapter: 1, sentence: 1, offset: 7, before_ms: 400 }));
        let texts: Vec<&str> = document.chapters.iter().map(|chapter| chapter.text.as_str()).collect();
        assert_eq!(texts, ["One\n\nFirst.", "Second. Third."]);
        assert!(document.chapters.iter().all(|chapter| chapter.headings.is_empty()), "nobody noted any");
    }

    #[test]
    fn a_link_from_before_there_were_phones_came_from_the_computer() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, &STEPS[..2]).unwrap();
        connection
            .execute(
                "INSERT INTO document (id, title, kind, origin, state, added_at, turn)
                 VALUES (3, 'Page', 'web', 'https://example.org/a', 'failed', 0, 0)",
                [],
            )
            .unwrap();
        let library = Library::from_connection(connection).unwrap();
        let origin = Origin { address: "https://example.org/a".to_string(), device: Device::Computer };
        assert_eq!(library.origin(3).unwrap(), Some(origin));
    }

    #[test]
    fn a_library_from_before_anything_could_be_saved_as_files_opens_with_nothing_under_way() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, &STEPS[..3]).unwrap();
        add(&connection, "kept");
        let library = Library::from_connection(connection).unwrap();
        assert_eq!(library.savings().unwrap(), []);
        assert_eq!(library.entries().unwrap()[0].title, "kept");
    }

    #[test]
    fn what_was_being_saved_before_there_were_levels_was_in_the_standard_one() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, &STEPS[..4]).unwrap();
        add(&connection, "kept");
        connection
            .execute_batch(
                "INSERT INTO saving (document, title, folder, path, voice, chapters, done, state, turn)
                 VALUES (1, 'kept', '/music', '/music/kept', 'bf_emma', 86, 80, 'wanted', 1);",
            )
            .unwrap();
        let library = Library::from_connection(connection).unwrap();
        let savings = library.savings().unwrap();
        assert_eq!((savings[0].level.as_str(), savings[0].done), ("standard", 80));
    }

    #[test]
    fn a_library_with_own_words_from_before_there_were_levels_keeps_them() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, &STEPS[..5]).unwrap();
        assert_eq!(version(&connection).unwrap(), 5);
        add(&connection, "kept");
        connection
            .execute_batch(
                "INSERT INTO own_word (word, said) VALUES ('Nguyen', 'win');
                 INSERT INTO saving (document, title, folder, path, voice, chapters, done, state, turn)
                 VALUES (1, 'kept', '/music', '/music/kept', 'bf_emma', 86, 80, 'stopped', 1);",
            )
            .unwrap();
        let mut library = Library::from_connection(connection).unwrap();
        assert_eq!(version(&library.connection).unwrap(), 6);
        let own = crate::OwnWord { word: "Nguyen".to_string(), said: "win".to_string() };
        assert_eq!(library.own_words().unwrap(), [own]);
        let mut saving = library.savings().unwrap().remove(0);
        assert_eq!(saving.level, "standard");
        // And it takes another level from now on.
        saving.level = "better".to_string();
        library.want_saving(&saving).unwrap();
        assert_eq!(library.savings().unwrap()[0].level, "better");
    }

    #[test]
    fn a_library_from_before_there_were_own_words_opens_with_an_empty_list() {
        let mut connection = Connection::open_in_memory().unwrap();
        prepare(&mut connection, &STEPS[..4]).unwrap();
        add(&connection, "kept");
        let library = Library::from_connection(connection).unwrap();
        assert_eq!(library.own_words().unwrap(), []);
        assert_eq!(library.entries().unwrap()[0].title, "kept");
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
