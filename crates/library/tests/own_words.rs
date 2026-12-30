//! The words that the person has said how to say.

use readaloud_library::{Library, OwnWord};

fn own(word: &str, said: &str) -> OwnWord {
    OwnWord { word: word.to_string(), said: said.to_string() }
}

#[test]
fn they_are_there_at_the_next_start_by_the_alphabet() {
    let folder = std::env::temp_dir().join(format!("readaloud-library-{}-words", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let file = folder.join("library.sqlite");
    {
        let mut library = Library::open(&file).unwrap().library;
        assert_eq!(library.own_words().unwrap(), []);
        for (word, said) in [("Saoirse", "SUR-sha"), ("gif", "jif"), ("Nguyen", "win")] {
            library.note_own_word(&own(word, said), None).unwrap();
        }
    }
    let library = Library::open(&file).unwrap().library;
    assert_eq!(
        library.own_words().unwrap(),
        [own("gif", "jif"), own("Nguyen", "win"), own("Saoirse", "SUR-sha")]
    );
    drop(library);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_word_is_there_once_for_each_way_of_writing_it() {
    let mut library = Library::in_memory().unwrap();
    library.note_own_word(&own("Reading", "redding"), None).unwrap();
    library.note_own_word(&own("reading", "reeding"), None).unwrap();
    library.note_own_word(&own("Reading", "RED-ing"), None).unwrap();
    assert_eq!(library.own_words().unwrap(), [own("Reading", "RED-ing"), own("reading", "reeding")]);
}

#[test]
fn it_is_changed_in_its_place_also_into_one_that_is_there() {
    let mut library = Library::in_memory().unwrap();
    library.note_own_word(&own("Nguyn", "win"), None).unwrap();
    library.note_own_word(&own("Nguyen", "win"), Some("Nguyn")).unwrap();
    assert_eq!(library.own_words().unwrap(), [own("Nguyen", "win")]);
    library.note_own_word(&own("Win", "win"), None).unwrap();
    library.note_own_word(&own("Win", "wine"), Some("Nguyen")).unwrap();
    assert_eq!(library.own_words().unwrap(), [own("Win", "wine")]);
    // Said otherwise, and written as before.
    library.note_own_word(&own("Win", "win"), Some("Win")).unwrap();
    assert_eq!(library.own_words().unwrap(), [own("Win", "win")]);
}

#[test]
fn it_is_forgotten_and_forgetting_it_twice_is_no_error() {
    let mut library = Library::in_memory().unwrap();
    library.note_own_word(&own("gif", "jif"), None).unwrap();
    library.forget_own_word("gif").unwrap();
    library.forget_own_word("gif").unwrap();
    assert_eq!(library.own_words().unwrap(), []);
}
