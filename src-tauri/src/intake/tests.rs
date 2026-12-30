//! Files and links as the window adds them. The documents are made here, and the pages are
//! served from this computer: no test reaches further.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use readaloud_ingest::IngestError;

use super::*;
use crate::contract::{EntryState, Event, Playback, Progress};
use crate::testing::{Folder, Stage, stage};

const NOTES: &str = "# My notes\n\nBuy milk. Call Ruth.\n\n## Later\n\nMend the roof.\n";
const PAGE: &str = r#"<!DOCTYPE html><html><head><title>Lighthouse sold | The Harbour Post</title>
    <meta property="og:site_name" content="The Harbour Post"><meta property="og:title" content="Lighthouse sold">
    <meta name="author" content="Ada Quay"></head><body><nav><a href="/">Home</a></nav><article><h1>Lighthouse sold</h1>
    <p>The lighthouse at the end of the harbour was sold on a Tuesday, and nobody on the quay could say who had bought it, or why.</p>
    <p>Its keeper, who had lit the lamp every evening for thirty years, heard about it from the baker, as one hears about most things.</p>
    <p>By Friday the new owner had come, looked at the stairs, counted them twice, and gone back to the city without a word.</p>
    </article></body></html>"#;

/// A web site on this computer. It answers one request after another, and none while it is
/// held.
struct Site {
    address: String,
    asked: Arc<AtomicUsize>,
    held: Arc<(Mutex<bool>, Condvar)>,
}

impl Site {
    /// `answer` is given how many requests came before, and gives the status, the kind of
    /// content and the content.
    fn new(answer: impl Fn(usize) -> (&'static str, &'static str, Vec<u8>) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/news", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let held = Arc::new((Mutex::new(false), Condvar::new()));
        let (count, gate) = (asked.clone(), held.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let before = count.fetch_add(1, Ordering::SeqCst);
                drop(gate.1.wait_while(gate.0.lock().unwrap(), |held| *held).unwrap());
                // Whoever asked may have gone.
                let _ = reply(stream, answer(before));
            }
        });
        Self { address, asked, held }
    }

    fn page() -> Self {
        Self::new(|_| ("200 OK", "text/html", PAGE.into()))
    }

    fn hold(&self, on: bool) {
        *self.held.0.lock().unwrap() = on;
        self.held.1.notify_all();
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.hold(false);
    }
}

fn reply(stream: TcpStream, (status, kind, body): (&str, &str, Vec<u8>)) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }
    let mut stream = reader.into_inner();
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n"
    )?;
    stream.write_all(&body)
}

fn entry(stage: &Stage, id: DocumentId) -> Entry {
    let entries = stage.session.library().unwrap().entries;
    entries.into_iter().find(|entry| entry.id == id).expect("it is in the list")
}

/// The entry once it is not being read in any more.
fn read_in(stage: &Stage, id: DocumentId) -> Entry {
    stage.wait("it to be read in", |stage| entry(stage, id).state != EntryState::Reading);
    entry(stage, id)
}

fn assert_ready(entry: &Entry) {
    assert!(matches!(entry.state, EntryState::Ready { progress: Progress::NotStarted, .. }), "{entry:?}");
}

fn problem(entry: &Entry) -> ProblemKind {
    let EntryState::Failed { problem } = &entry.state else { panic!("{entry:?} has not failed") };
    problem.kind
}

/// Title, kind and source.
fn about(entry: &Entry) -> (&str, &str, Option<&str>) {
    (&entry.title, entry.kind, entry.source.as_deref())
}

#[test]
fn a_file_is_in_the_list_at_once_and_can_be_opened_when_it_has_been_read_in() {
    let folder = Folder::new("intake-files");
    let stage = stage(&folder);
    let added = stage.session.add_file("to_do.md", NOTES.into()).unwrap();
    assert_eq!(about(&added), ("to do", "markdown", Some("to_do.md")));
    assert_eq!(added.state, EntryState::Reading);

    let read = read_in(&stage, added.id);
    assert_eq!(about(&read), ("My notes", "markdown", Some("to_do.md")));
    assert_ready(&read);
    stage.until(
        "the window to be told",
        |event| matches!(event, Event::Library(library) if library.entries[0].title == "My notes"),
    );
    let document = stage.session.open(added.id).unwrap();
    let said: Vec<&str> = document.sentences.iter().map(|sentence| sentence.text.as_str()).collect();
    assert_eq!(said, ["My notes", "Buy milk.", "Call Ruth.", "Later", "Mend the roof."]);
    stage.session.play(None);
    stage.until_playing(0, 0);
}

#[test]
fn a_heading_stays_a_heading_and_is_read_as_a_sentence_of_its_own() {
    let folder = Folder::new("intake-headings");
    let id = {
        let stage = stage(&folder);
        let book =
            "# One\n\n## At sea\n\nIt rained. It blew.\n\n# Two\n\nIt cleared.\n\n### Home?\n\nNot yet.\n";
        let id = stage.session.add_file("book.md", book.into()).unwrap().id;
        assert_ready(&read_in(&stage, id));
        id
    };
    let stage = stage(&folder);
    let headings = |chapter| {
        let document = stage.session.view(id, Some(chapter)).unwrap();
        let is_heading = |paragraph| document.headings.contains(&paragraph);
        let said = document.sentences.into_iter();
        said.map(|sentence| (sentence.text, is_heading(sentence.paragraph))).collect::<Vec<_>>()
    };
    let said = |text: &str, heading| (text.to_string(), heading);
    let (heading, prose) = (true, false);
    assert_eq!(
        headings(0),
        [said("One", heading), said("At sea", heading), said("It rained.", prose), said("It blew.", prose)]
    );
    assert_eq!(
        headings(1),
        [said("Two", heading), said("It cleared.", prose), said("Home?", heading), said("Not yet.", prose)]
    );
    assert_eq!(stage.session.open(id).unwrap().headings, [0, 1]);
}

#[test]
fn a_file_is_what_its_content_says_and_is_still_from_the_file() {
    let folder = Folder::new("intake-kinds");
    let stage = stage(&folder);
    let page = stage.session.add_file("saved.html", PAGE.into()).unwrap();
    assert_eq!(page.kind, "text", "only a link is called a web page before it has been read in");
    let page = read_in(&stage, page.id);
    assert_eq!(about(&page), ("Lighthouse sold", "web", Some("saved.html")));
    assert_eq!(page.author.as_deref(), Some("Ada Quay"));

    let text = stage.session.add_file("Letter.txt", "Dear Ruth.\n\nCome soon.".into()).unwrap();
    assert_eq!(about(&read_in(&stage, text.id)), ("Letter", "text", Some("Letter.txt")));
}

#[test]
fn a_file_that_cannot_be_read_stays_with_the_reason_and_the_next_one_is_read() {
    let folder = Folder::new("intake-failures");
    let stage = stage(&folder);
    let mut locked = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec();
    locked.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
    // One more than the 32 MiB that a text may have.
    let large = vec![b'a'; 32 * 1024 * 1024 + 1];
    let add = |name: &str, bytes: Vec<u8>| stage.session.add_file(name, bytes).unwrap().id;
    let photo = add("photo.png", b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec());
    let empty = add("empty.txt", Vec::new());
    let large = add("large.txt", large);
    let locked = add("locked.docx", locked);
    let broken = add("broken.pdf", b"%PDF-1.7 and nothing else".to_vec());
    let last = add("last.txt", "The last one.".into());

    assert_ready(&read_in(&stage, last));
    for (id, reason) in [
        (photo, ProblemKind::UnknownFile),
        (empty, ProblemKind::NoWords),
        (large, ProblemKind::TooLarge),
        (locked, ProblemKind::Password),
        (broken, ProblemKind::Other),
    ] {
        let entry = entry(&stage, id);
        assert_eq!(problem(&entry), reason, "{entry:?}");
    }
    assert_eq!(entry(&stage, photo).title, "photo");
    assert!(stage.session.open(photo).is_err());
}

#[test]
fn every_reason_the_readers_have_is_one_the_window_has_words_for() {
    let why = String::new;
    for (error, kind) in [
        (IngestError::Unsupported(why()), FailureKind::UnknownFile),
        (IngestError::Protected(why()), FailureKind::CopyProtected),
        (IngestError::Password(why()), FailureKind::Password),
        (IngestError::OnlyPictures(why()), FailureKind::PicturesOnly),
        (IngestError::NoArticle(why()), FailureKind::NoArticle),
        (IngestError::Unreachable(why()), FailureKind::PageUnreachable),
        (IngestError::Empty, FailureKind::NoWords),
        (IngestError::TooLarge(why()), FailureKind::TooLarge),
        (IngestError::Damaged(why()), FailureKind::Other),
    ] {
        assert_eq!(failure(&error), Failure { kind, detail: error.to_string() });
    }
}

#[test]
fn a_link_is_named_by_its_address_until_its_page_says_what_it_is() {
    let folder = Folder::new("intake-link");
    let stage = stage(&folder);
    let site = Site::page();
    let added = stage.session.add_link(&format!(" {}\n", site.address), Device::Computer).unwrap();
    assert_eq!(about(&added), (site.address.as_str(), "web", Some("127.0.0.1")));
    assert_eq!(added.state, EntryState::Reading);
    let read = read_in(&stage, added.id);
    assert_eq!(about(&read), ("Lighthouse sold", "web", Some("The Harbour Post")));
    assert_eq!(read.author.as_deref(), Some("Ada Quay"));
    assert_ready(&read);

    assert!(stage.session.add_link("  ", Device::Computer).is_err());
    assert_eq!(stage.session.library().unwrap().entries.len(), 1);
}

#[test]
fn a_link_to_a_file_becomes_a_document_of_that_kind() {
    let folder = Folder::new("intake-link-file");
    let stage = stage(&folder);
    let site = Site::new(|_| ("200 OK", "text/plain", "A plain letter.\n\nCome soon.".into()));
    let id = stage.session.add_link(&site.address, Device::Computer).unwrap().id;
    assert_eq!(about(&read_in(&stage, id)), ("news", "text", Some("127.0.0.1")));
}

#[test]
fn several_are_read_one_after_another_while_the_app_goes_on() {
    let folder = Folder::new("intake-order");
    let stage = stage(&folder);
    let site = Site::page();
    site.hold(true);
    let first = stage.session.add_link(&site.address, Device::Computer).unwrap().id;
    let second = stage.session.add_file("second.md", NOTES.into()).unwrap().id;
    let third = stage.session.add_link(&site.address, Device::Computer).unwrap().id;
    let fourth = stage.session.add_file("fourth.txt", "The fourth.".into()).unwrap().id;
    stage.wait("the page to be asked for", |_| site.asked() == 1);

    // The first keeps the others waiting, and nobody else.
    let text = stage.session.add_text("One. Two.".to_string(), None).unwrap().id;
    stage.session.open(text).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    let order = [first, second, third, fourth];
    assert!(order.iter().all(|&id| entry(&stage, id).state == EntryState::Reading));

    site.hold(false);
    let is_ready = |library: &crate::contract::Library, id| {
        let entry = library.entries.iter().find(|entry| entry.id == id).unwrap();
        matches!(entry.state, EntryState::Ready { .. })
    };
    let seen = stage.until(
        "the last of them",
        |event| matches!(event, Event::Library(library) if is_ready(library, fourth)),
    );
    for event in &seen {
        let Event::Library(library) = event else { continue };
        let ready = order.map(|id| is_ready(library, id));
        assert!(ready.is_sorted_by(|before, after| before >= after), "one overtook another: {ready:?}");
    }
    assert!(matches!(stage.session.playback(), Playback::Playing(_)));
}

#[test]
fn a_link_that_failed_is_fetched_again_when_asked_and_once_only() {
    let folder = Folder::new("intake-retry");
    let stage = stage(&folder);
    let site = Site::new(|before| match before {
        0 => ("503 Service Unavailable", "text/html", Vec::new()),
        _ => ("200 OK", "text/html", PAGE.into()),
    });
    let id = stage.session.add_link(&site.address, Device::Computer).unwrap().id;
    let failed = read_in(&stage, id);
    assert_eq!(problem(&failed), ProblemKind::PageUnreachable);
    assert_eq!(about(&failed), (site.address.as_str(), "web", Some("127.0.0.1")));

    site.hold(true);
    for _ in ["pressed", "pressed twice"] {
        assert_eq!(stage.session.retry(id, Device::Computer).unwrap().state, EntryState::Reading);
    }
    site.hold(false);
    let read = read_in(&stage, id);
    assert_eq!(about(&read), ("Lighthouse sold", "web", Some("The Harbour Post")));
    assert!(stage.session.retry(id, Device::Computer).is_err(), "it is there");

    // What comes after it has been read only when nothing of it is left to do.
    let last = stage.session.add_file("last.txt", "Last.".into()).unwrap().id;
    assert_ready(&read_in(&stage, last));
    assert_eq!(site.asked(), 2);
}

#[test]
fn a_file_that_failed_cannot_be_tried_again_and_stays_as_it_is() {
    let folder = Folder::new("intake-retry-file");
    let stage = stage(&folder);
    let id = stage.session.add_file("empty.txt", Vec::new()).unwrap().id;
    let failed = read_in(&stage, id);
    assert_eq!(stage.session.retry(id, Device::Computer).unwrap_err().kind, ProblemKind::Other);
    assert_eq!(entry(&stage, id), failed);
    assert!(stage.session.retry(id + 1, Device::Computer).is_err(), "nor can one that is not there");
}

#[test]
fn a_link_from_a_phone_never_reaches_into_the_house_also_when_the_computer_tries_it_again() {
    let folder = Folder::new("intake-reach");
    let site = Site::page();
    let (from_phone, from_here) = {
        let stage = stage(&folder);
        let from_phone = stage.session.add_link(&site.address, Device::Phone).unwrap().id;
        assert_eq!(problem(&read_in(&stage, from_phone)), ProblemKind::PageUnreachable);
        // One of the computer's own is not opened up by a phone that asks for it.
        let gone = Site::new(|_| ("503 Service Unavailable", "text/html", Vec::new()));
        let from_here = stage.session.add_link(&gone.address, Device::Computer).unwrap().id;
        assert_eq!(problem(&read_in(&stage, from_here)), ProblemKind::PageUnreachable);
        stage.session.retry(from_here, Device::Phone).unwrap();
        assert_eq!(problem(&read_in(&stage, from_here)), ProblemKind::PageUnreachable);
        assert_eq!(gone.asked(), 1);
        stage.session.retry(from_here, Device::Computer).unwrap();
        assert_eq!(problem(&read_in(&stage, from_here)), ProblemKind::PageUnreachable);
        assert_eq!(gone.asked(), 2, "the computer may go there");
        (from_phone, from_here)
    };
    assert_ne!(from_phone, from_here);

    // Where it came from is still known when the app is opened again.
    let stage = stage(&folder);
    stage.session.retry(from_phone, Device::Computer).unwrap();
    assert_eq!(problem(&read_in(&stage, from_phone)), ProblemKind::PageUnreachable);
    assert_eq!(site.asked(), 0);
}

#[test]
fn a_name_that_was_given_meanwhile_stays_and_what_was_removed_does_not_come_back() {
    let folder = Folder::new("intake-meanwhile");
    let stage = stage(&folder);
    let site = Site::page();
    site.hold(true);
    let renamed = stage.session.add_link(&site.address, Device::Computer).unwrap().id;
    let removed = stage.session.add_file("removed.txt", "Gone.".into()).unwrap().id;
    let last = stage.session.add_file("last.txt", "Last.".into()).unwrap().id;
    stage.session.rename(renamed, "My lighthouse").unwrap();
    stage.session.remove(removed).unwrap();
    site.hold(false);
    assert_ready(&read_in(&stage, last));
    assert_eq!(about(&entry(&stage, renamed)), ("My lighthouse", "web", Some("The Harbour Post")));
    assert_eq!(stage.session.library().unwrap().entries.len(), 2);
}

#[test]
fn closing_the_app_does_not_wait_for_a_page_and_only_what_was_not_read_in_has_failed() {
    let folder = Folder::new("intake-close");
    let site = Site::page();
    let (ready, link, file) = {
        let stage = stage(&folder);
        let ready = stage.session.add_file("ready.txt", "Ready.".into()).unwrap().id;
        read_in(&stage, ready);
        site.hold(true);
        let link = stage.session.add_link(&site.address, Device::Computer).unwrap().id;
        let file = stage.session.add_file("behind.txt", "Behind it.".into()).unwrap().id;
        stage.wait("the page to be asked for", |_| site.asked() == 1);
        let closing = Instant::now();
        stage.session.close();
        drop(stage);
        // A page that does not answer is given up after 45 seconds.
        assert!(closing.elapsed() < Duration::from_secs(30), "{:?}", closing.elapsed());
        (ready, link, file)
    };

    let stage = stage(&folder);
    assert_ready(&entry(&stage, ready));
    assert_eq!(problem(&entry(&stage, link)), ProblemKind::Other);
    assert_eq!(problem(&entry(&stage, file)), ProblemKind::Other);
    site.hold(false);
    stage.session.retry(link, Device::Computer).unwrap();
    assert_ready(&read_in(&stage, link));
}
