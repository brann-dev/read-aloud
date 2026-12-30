//! What is kept of the documents that are being saved as files.

use std::path::PathBuf;

use readaloud_library::{
    Arrival, Chapter, Contents, DocumentId, Kind, Library, LibraryError, Saving, SavingFailure,
    SavingFailureKind, SavingState,
};

fn add(library: &mut Library, title: &str) -> DocumentId {
    let arrival = Arrival { title: title.to_string(), kind: Kind::Pasted, source: None, origin: None };
    let chapter = Chapter { title: None, text: "One.".to_string(), headings: Vec::new(), estimated_ms: 1 };
    library.add(&arrival, &Contents { chapters: vec![chapter], ..Contents::default() }).unwrap().id
}

fn wanted(document: DocumentId) -> Saving {
    Saving {
        document,
        title: "Book".to_string(),
        folder: "/music".to_string(),
        path: "/music/Book".to_string(),
        voice: "af_heart".to_string(),
        level: "better".to_string(),
        chapters: 12,
        done: 0,
        state: SavingState::Wanted,
    }
}

#[test]
fn what_was_wanted_is_there_at_the_next_start_in_the_order_it_was_asked_for() {
    let folder = std::env::temp_dir().join(format!("readaloud-library-{}-savings", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let file: PathBuf = folder.join("library.sqlite");
    let (first, second, third);
    {
        let mut library = Library::open(&file).unwrap().library;
        first = add(&mut library, "First");
        second = add(&mut library, "Second");
        third = add(&mut library, "Third");
        for document in [third, first, second] {
            library.want_saving(&wanted(document)).unwrap();
        }
        let full = SavingFailure { kind: SavingFailureKind::NoSpace, detail: "full".to_string() };
        library.note_saving(third, 3, &SavingState::Failed(full)).unwrap();
        library.note_saving(first, 12, &SavingState::Finished { audio_ms: 90_000 }).unwrap();
        library.note_saving(second, 5, &SavingState::Stopped).unwrap();
    }
    let library = Library::open(&file).unwrap().library;
    let full = SavingFailure { kind: SavingFailureKind::NoSpace, detail: "full".to_string() };
    assert_eq!(
        library.savings().unwrap(),
        [
            Saving { done: 3, state: SavingState::Failed(full), ..wanted(third) },
            Saving { done: 12, state: SavingState::Finished { audio_ms: 90_000 }, ..wanted(first) },
            Saving { done: 5, state: SavingState::Stopped, ..wanted(second) },
        ]
    );
    drop(library);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn asking_again_puts_it_at_the_end_in_place_of_what_was_there() {
    let mut library = Library::in_memory().unwrap();
    let (first, second) = (add(&mut library, "First"), add(&mut library, "Second"));
    library.want_saving(&wanted(first)).unwrap();
    library.note_saving(first, 4, &SavingState::Stopped).unwrap();
    library.want_saving(&wanted(second)).unwrap();
    let elsewhere = Saving { folder: "/stick".to_string(), path: "/stick/Book".to_string(), ..wanted(first) };
    library.want_saving(&elsewhere).unwrap();
    assert_eq!(library.savings().unwrap(), [wanted(second), elsewhere]);
}

#[test]
fn it_goes_when_it_is_forgotten_and_with_its_document() {
    let mut library = Library::in_memory().unwrap();
    let (first, second) = (add(&mut library, "First"), add(&mut library, "Second"));
    library.want_saving(&wanted(first)).unwrap();
    library.want_saving(&wanted(second)).unwrap();
    library.forget_saving(first).unwrap();
    library.forget_saving(first).unwrap();
    assert_eq!(library.savings().unwrap(), [wanted(second)]);
    library.remove(second).unwrap();
    assert!(library.savings().unwrap().is_empty());
}

#[test]
fn there_is_none_of_a_document_that_is_not_there() {
    let mut library = Library::in_memory().unwrap();
    assert!(matches!(library.want_saving(&wanted(7)), Err(LibraryError::NoSuchDocument(7))));
    let noted = library.note_saving(7, 1, &SavingState::Stopped);
    assert!(matches!(noted, Err(LibraryError::NoSuchDocument(7))));
}
