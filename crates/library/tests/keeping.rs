//! The library as the app uses it: what is kept, and what happens to a file that is not
//! as it should be.

use std::path::{Path, PathBuf};

use readaloud_library::{
    Arrival, Chapter, Contents, Device, DocumentId, Entry, Failure, FailureKind, Kind, Library, LibraryError,
    Origin, Place, Progress, State,
};

/// A folder of its own for one test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("readaloud-library-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("deeper").join("library.sqlite")
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.0.join("deeper"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn arrival(title: &str, kind: Kind) -> Arrival {
    Arrival { title: title.to_string(), kind, source: None, origin: None }
}

fn origin(address: &str, device: Device) -> Origin {
    Origin { address: address.to_string(), device }
}

fn chapter(title: Option<&str>, text: &str, estimated_ms: u32) -> Chapter {
    Chapter { title: title.map(str::to_string), text: text.to_string(), headings: Vec::new(), estimated_ms }
}

fn contents(chapters: Vec<Chapter>) -> Contents {
    Contents { chapters, ..Contents::default() }
}

/// Three chapters of one, two and three seconds.
fn add_book(library: &mut Library, title: &str) -> DocumentId {
    let chapters = vec![
        chapter(Some("One"), "First. Second.", 1000),
        chapter(None, "Third.\n\nFourth.", 2000),
        chapter(Some("Three"), "Fifth.", 3000),
    ];
    library.add(&arrival(title, Kind::Epub), &contents(chapters)).unwrap().id
}

fn add_text(library: &mut Library, title: &str) -> DocumentId {
    library.add(&arrival(title, Kind::Pasted), &contents(vec![chapter(None, "Only this.", 500)])).unwrap().id
}

fn titles(library: &Library) -> Vec<String> {
    library.entries().unwrap().into_iter().map(|entry| entry.title).collect()
}

fn progress(entry: &Entry) -> Progress {
    let State::Ready { progress, .. } = entry.state else { panic!("{entry:?} is not ready") };
    progress
}

fn open(path: &Path) -> Library {
    let opened = Library::open(path).unwrap();
    assert_eq!(opened.set_aside, None);
    opened.library
}

#[test]
fn what_is_added_is_there_at_the_next_start() {
    let scratch = Scratch::new("round");
    let id = {
        let mut library = open(&scratch.file());
        let arrival = Arrival {
            title: "book.epub".to_string(),
            kind: Kind::Epub,
            source: Some("book.epub".to_string()),
            origin: Some(origin("/home/someone/book.epub", Device::Computer)),
        };
        let contents = Contents {
            title: Some("The Book".to_string()),
            author: Some("A. Writer".to_string()),
            chapters: vec![chapter(Some("One"), "Caf\u{e9}.\n\nMore.", 1000), chapter(None, "End.", 500)],
            ..Contents::default()
        };
        library.add(&arrival, &contents).unwrap().id
    };
    let library = open(&scratch.file());
    let entries = library.entries().unwrap();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!((entry.id, entry.title.as_str(), entry.kind), (id, "The Book", Kind::Epub));
    assert_eq!((entry.source.as_deref(), entry.author.as_deref()), (Some("book.epub"), Some("A. Writer")));
    assert!(entry.added_at > 1_700_000_000_000, "{}", entry.added_at);
    assert_eq!(entry.state, State::Ready { estimated_ms: 1500, progress: Progress::NotStarted });
    assert_eq!(library.origin(id).unwrap(), Some(origin("/home/someone/book.epub", Device::Computer)));

    let document = library.document(id).unwrap();
    assert_eq!(document.title, "The Book");
    assert_eq!(
        document.chapters,
        [chapter(Some("One"), "Caf\u{e9}.\n\nMore.", 1000), chapter(None, "End.", 500)]
    );
    assert_eq!(document.place, None);
}

#[test]
fn the_guesses_at_the_lengths_can_be_made_anew_and_nothing_else_changes() {
    let scratch = Scratch::new("lengths");
    let mut library = open(&scratch.file());
    let chapters =
        vec![Chapter { headings: vec![0], ..chapter(Some("One"), "One.", 900) }, chapter(None, "Two.", 300)];
    let id = library.add(&arrival("Book", Kind::Epub), &contents(chapters.clone())).unwrap().id;
    let other = library.add(&arrival("Other", Kind::Epub), &contents(chapters.clone())).unwrap().id;
    library.note_lengths(id, &[1000, 300]).unwrap();
    let mut library = open(&scratch.file());
    let new = [Chapter { estimated_ms: 1000, ..chapters[0].clone() }, chapters[1].clone()];
    assert_eq!(library.document(id).unwrap().chapters, new);
    assert_eq!(library.document(other).unwrap().chapters, chapters);
    let State::Ready { estimated_ms, .. } = library.entry(id).unwrap().state else { panic!("it is ready") };
    assert_eq!(estimated_ms, 1300);
    // A chapter that is not there gets none.
    library.note_lengths(id, &[1000, 300, 7]).unwrap();
    assert_eq!(library.document(id).unwrap().chapters, new);
}

#[test]
fn the_headings_of_every_chapter_are_there_at_the_next_start() {
    let scratch = Scratch::new("headings");
    let chapters = vec![
        Chapter { headings: vec![0, 2], ..chapter(Some("One"), "One\n\nFirst.\n\nMore\n\nSecond.", 900) },
        chapter(None, "Third.", 300),
        Chapter { headings: vec![1], ..chapter(None, "Fourth.\n\nLast\n\nFifth.", 600) },
    ];
    let id = open(&scratch.file()).add(&arrival("Book", Kind::Epub), &contents(chapters.clone())).unwrap().id;
    let mut library = open(&scratch.file());
    assert_eq!(library.document(id).unwrap().chapters, chapters);

    // They go with their document, and another has none of them.
    library.remove(id).unwrap();
    let next = add_book(&mut library, "Next");
    assert!(library.document(next).unwrap().chapters.iter().all(|chapter| chapter.headings.is_empty()));
}

#[test]
fn the_place_is_there_at_the_next_start_and_says_how_much_is_left() {
    let scratch = Scratch::new("place");
    let place = Place { chapter: 1, sentence: 1, offset: 8, before_ms: 900 };
    let id = {
        let mut library = open(&scratch.file());
        let id = add_book(&mut library, "Book");
        library.save_place(id, &place).unwrap();
        id
    };
    let mut library = open(&scratch.file());
    assert_eq!(library.document(id).unwrap().place, Some(place));
    assert_eq!(
        progress(&library.entry(id).unwrap()),
        Progress::Started { left_ms: 6000 - 1000 - 900, chapter: 1, chapters: 3 }
    );

    library.finish(id).unwrap();
    assert_eq!(progress(&library.entry(id).unwrap()), Progress::Finished);
    assert_eq!(library.document(id).unwrap().place, None, "it is heard again from the beginning");

    library.save_place(id, &Place { chapter: 0, sentence: 0, offset: 0, before_ms: 0 }).unwrap();
    assert_eq!(
        progress(&library.entry(id).unwrap()),
        Progress::Started { left_ms: 6000, chapter: 0, chapters: 3 }
    );
}

#[test]
fn the_list_has_the_last_opened_or_added_first() {
    let mut library = Library::in_memory().unwrap();
    let first = add_text(&mut library, "first");
    let second = add_text(&mut library, "second");
    assert_eq!(titles(&library), ["second", "first"]);
    assert_eq!(library.last_opened().unwrap(), None);

    library.note_opened(first).unwrap();
    assert_eq!(titles(&library), ["first", "second"]);
    add_text(&mut library, "third");
    assert_eq!(titles(&library), ["third", "first", "second"]);
    assert_eq!(library.last_opened().unwrap(), Some(first), "adding is not opening");

    library.note_opened(second).unwrap();
    assert_eq!(library.last_opened().unwrap(), Some(second));
    library.remove(second).unwrap();
    assert_eq!(library.last_opened().unwrap(), Some(first));
}

#[test]
fn a_title_is_changed_and_a_document_removed_with_its_text() {
    let scratch = Scratch::new("remove");
    let mut library = open(&scratch.file());
    let id = add_book(&mut library, "Book");
    library.rename(id, "Another name").unwrap();
    assert_eq!(titles(&library), ["Another name"]);
    library.remove(id).unwrap();
    assert!(library.entries().unwrap().is_empty());
    assert!(matches!(library.document(id), Err(LibraryError::NoSuchDocument(missing)) if missing == id));

    let next = add_text(&mut library, "next");
    assert_ne!(next, id, "a number is never used twice");
    assert_eq!(library.document(next).unwrap().chapters.len(), 1);
}

#[test]
fn what_is_done_to_a_document_that_is_not_there_is_an_error() {
    let mut library = Library::in_memory().unwrap();
    let place = Place { chapter: 0, sentence: 0, offset: 0, before_ms: 0 };
    let results = [
        library.rename(7, "x"),
        library.remove(7),
        library.note_opened(7),
        library.save_place(7, &place),
        library.finish(7),
        library.fill(7, &contents(vec![chapter(None, "x", 1)])).map(drop),
        library.origin(7).map(drop),
    ];
    for result in results {
        assert!(matches!(result, Err(LibraryError::NoSuchDocument(7))), "{result:?}");
    }
}

#[test]
fn a_document_that_is_being_read_in_is_listed_and_cannot_be_opened_until_it_is_there() {
    let mut library = Library::in_memory().unwrap();
    let link = Arrival { source: Some("example.org".to_string()), ..arrival("report.pdf", Kind::Web) };
    let entry = library.add_reading(&link).unwrap();
    assert_eq!(entry.state, State::Reading);
    assert_eq!(titles(&library), ["report.pdf"]);
    assert!(matches!(library.document(entry.id), Err(LibraryError::NotReady(_))));

    let found = Contents {
        title: Some("Annual report".to_string()),
        kind: Some(Kind::Pdf),
        chapters: vec![chapter(None, "Numbers.", 700)],
        ..Contents::default()
    };
    let filled = library.fill(entry.id, &found).unwrap();
    assert_eq!((filled.title.as_str(), filled.kind), ("Annual report", Kind::Pdf));
    assert_eq!(filled.source.as_deref(), Some("example.org"), "nothing better was found");
    assert_eq!(filled.state, State::Ready { estimated_ms: 700, progress: Progress::NotStarted });
    assert_eq!(library.document(entry.id).unwrap().chapters.len(), 1);
    assert!(matches!(library.fill(entry.id, &found), Err(LibraryError::AlreadyReady(_))));
}

#[test]
fn a_document_that_failed_says_why_until_it_is_tried_again() {
    let mut library = Library::in_memory().unwrap();
    let link = Arrival {
        origin: Some(origin("https://example.org/a", Device::Phone)),
        ..arrival("example.org", Kind::Web)
    };
    let id = library.add_reading(&link).unwrap().id;
    let failure = Failure { kind: FailureKind::PageUnreachable, detail: "timed out".to_string() };
    assert_eq!(library.fail(id, &failure).unwrap().state, State::Failed(failure));
    assert!(matches!(library.document(id), Err(LibraryError::NotReady(_))));

    assert_eq!(library.read_again(id).unwrap().state, State::Reading);
    assert_eq!(library.origin(id).unwrap(), Some(origin("https://example.org/a", Device::Phone)));
    let source = Some("The Example".to_string());
    let found = Contents { source, ..contents(vec![chapter(None, "There after all.", 900)]) };
    let filled = library.fill(id, &found).unwrap();
    assert!(matches!(filled.state, State::Ready { .. }));
    assert_eq!((filled.kind, filled.source.as_deref()), (Kind::Web, Some("The Example")));
}

#[test]
fn a_document_without_chapters_is_refused_and_leaves_nothing_behind() {
    let mut library = Library::in_memory().unwrap();
    let refused = library.add(&arrival("empty", Kind::Text), &Contents::default());
    assert!(matches!(refused, Err(LibraryError::NoChapters(_))));
    assert!(library.entries().unwrap().is_empty());
}

#[test]
fn what_was_being_read_in_when_the_app_was_closed_has_failed() {
    let scratch = Scratch::new("cut-off");
    let id = {
        let mut library = open(&scratch.file());
        add_text(&mut library, "ready");
        library.add_reading(&arrival("report.pdf", Kind::Pdf)).unwrap().id
    };
    let library = open(&scratch.file());
    let State::Failed(failure) = library.entry(id).unwrap().state else { panic!("it has failed") };
    assert_eq!(failure.kind, FailureKind::Other);
    assert_eq!(library.entries().unwrap().len(), 2);
}

#[test]
fn a_file_of_a_newer_version_is_refused_and_not_touched() {
    let scratch = Scratch::new("newer");
    let path = scratch.file();
    {
        let mut library = open(&path);
        add_text(&mut library, "kept");
        library.add_reading(&arrival("half", Kind::Pdf)).unwrap();
    }
    // The version is a number at a fixed place in the file's first page.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[60..64].copy_from_slice(&900_u32.to_be_bytes());
    std::fs::write(&path, &bytes).unwrap();

    assert!(matches!(Library::open(&path), Err(LibraryError::Newer { found: 900, .. })));
    assert!(std::fs::read(&path).unwrap() == bytes, "not a byte of it has changed");
    assert_eq!(scratch.names(), ["library.sqlite"]);
}

#[test]
fn a_file_that_is_no_library_is_kept_aside_and_a_new_one_started() {
    let scratch = Scratch::new("no-library");
    let path = scratch.file();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    for number in 1..=2 {
        let rubbish = format!("this is rubbish number {number}, and not a database at all").repeat(50);
        std::fs::write(&path, &rubbish).unwrap();
        let mut opened = Library::open(&path).unwrap();
        let kept = opened.set_aside.expect("it says where the damaged file is");
        assert_eq!(kept.file_name().unwrap(), format!("library-damaged-{number}.sqlite").as_str());
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), rubbish);
        assert!(opened.library.entries().unwrap().is_empty());
        add_text(&mut opened.library, "new");
    }
    assert_eq!(titles(&open(&path)), ["new"], "the new file is an ordinary one");
}

#[test]
fn a_library_damaged_in_the_middle_is_kept_aside_whole() {
    let scratch = Scratch::new("damaged");
    let path = scratch.file();
    {
        let mut library = open(&path);
        for number in 0..40 {
            let text = "A sentence of some length. ".repeat(400);
            library
                .add(
                    &arrival(&format!("text {number}"), Kind::Pasted),
                    &contents(vec![chapter(None, &text, 1)]),
                )
                .unwrap();
        }
    }
    let mut bytes = std::fs::read(&path).unwrap();
    let middle = bytes.len() / 2;
    for byte in &mut bytes[middle..middle + 40_000] {
        *byte = 0xA5;
    }
    std::fs::write(&path, &bytes).unwrap();

    let opened = Library::open(&path).unwrap();
    let kept = opened.set_aside.expect("it says where the damaged file is");
    assert!(std::fs::read(&kept).unwrap() == bytes, "it is kept as it was found");
    assert!(opened.library.entries().unwrap().is_empty());
}
