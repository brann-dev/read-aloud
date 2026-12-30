//! Files and links on their way into the library. Each is in the list at once, and is read in
//! on a thread of its own here, one after another in the order they came.

#[cfg(test)]
mod tests;
mod waiting;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, Weak};

use readaloud_ingest::{self as ingest, IngestError, Reach};
use readaloud_library::{
    Arrival, Chapter, Contents, Device, DocumentId, Failure, FailureKind, Kind, Library, LibraryError,
    Origin, State,
};

use crate::contract::{Entry, Problem, ProblemKind};
use crate::lock;
use crate::opened;
use crate::shelf::Shelf;
use waiting::{Waiting, WaitingRoom};

/// What the readers of files were tried with: a program's main thread. A thread has a quarter
/// of it unless it asks, and a file made to do harm must not get further here than it did there.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// Something to read in.
enum Source {
    File { name: String, bytes: Waiting },
    Link { address: String, reach: Reach },
}

struct Job {
    id: DocumentId,
    /// What it is called until it says itself what it is.
    called: String,
    source: Source,
}

pub struct Intake {
    shelf: Arc<Shelf>,
    /// Held from the moment something is put into the list until its job is sent, so that the
    /// jobs are in the order of the list.
    jobs: Mutex<Sender<Job>>,
    /// Where large files wait for their turn.
    room: WaitingRoom,
}

impl Intake {
    /// `folder` is for the files that wait. What was left there long ago is cleared away.
    pub fn start(shelf: Arc<Shelf>, folder: PathBuf) -> Self {
        let (jobs, inbox) = channel();
        // The thread does not keep the library open, and nobody waits for it: a page may take
        // most of a minute to answer, and closing the app must not.
        let library = Arc::downgrade(&shelf);
        let started = std::thread::Builder::new()
            .name("intake".to_string())
            .stack_size(STACK_BYTES)
            .spawn(move || work(&inbox, &library));
        // Without the thread its inbox is gone, and every job is told so when it is sent.
        drop(started);
        Self { shelf, jobs: Mutex::new(jobs), room: WaitingRoom::open(folder) }
    }

    pub fn file(&self, name: &str, bytes: Vec<u8>) -> Result<Entry, Problem> {
        let title = Some(ingest::title_from(name)).filter(|title| !title.is_empty());
        let arrival = Arrival {
            title: title.unwrap_or_else(|| name.to_string()),
            kind: kind_by_name(name),
            source: Some(name.to_string()),
            origin: None,
        };
        self.add(&arrival, Source::File { name: name.to_string(), bytes: self.room.keep(bytes) })
    }

    /// `device` is where the link was added. That is kept with it.
    pub fn link(&self, address: &str, device: Device) -> Result<Entry, Problem> {
        let address = address.trim();
        if address.is_empty() {
            let detail = "there is no link".to_string();
            return Err(Problem { kind: ProblemKind::PageUnreachable, detail });
        }
        let arrival = Arrival {
            title: address.to_string(),
            kind: Kind::Web,
            source: ingest::site_of(address),
            origin: Some(Origin { address: address.to_string(), device }),
        };
        self.add(&arrival, Source::Link { address: address.to_string(), reach: reach(device) })
    }

    fn add(&self, arrival: &Arrival, source: Source) -> Result<Entry, Problem> {
        let jobs = lock(&self.jobs);
        let entry = self.shelf.change(|library| library.add_reading(arrival))?;
        self.send(&jobs, entry, arrival.title.clone(), source)
    }

    /// Fetches a link that has failed once more. One that is on its way already stays so. What
    /// was in a file is not kept: it cannot be read again from here. `device` is where it is
    /// asked for. A link that came from a phone is one from a phone for good, whoever asks.
    pub fn again(&self, id: DocumentId, device: Device) -> Result<Entry, Problem> {
        let jobs = lock(&self.jobs);
        let (origin, entry) = self.shelf.look(|library| Ok((library.origin(id)?, library.entry(id)?)))?;
        let Some(origin) = origin else {
            return Err(Problem::other(format!(
                "document {id} is no link, and what it was read from is gone"
            )));
        };
        if entry.state == State::Reading {
            return Ok(entry.into());
        }
        let entry = self.shelf.change(|library| library.read_again(id))?;
        let reach = if origin.device == Device::Phone { Reach::Public } else { reach(device) };
        self.send(&jobs, entry, origin.address.clone(), Source::Link { address: origin.address, reach })
    }

    fn send(
        &self,
        jobs: &Sender<Job>,
        entry: readaloud_library::Entry,
        called: String,
        source: Source,
    ) -> Result<Entry, Problem> {
        let id = entry.id;
        if jobs.send(Job { id, called, source }).is_ok() {
            return Ok(entry.into());
        }
        let detail = "there is nothing that reads it in".to_string();
        let failure = Failure { kind: FailureKind::Other, detail };
        self.shelf.change(|library| library.fail(id, &failure)).map(Entry::from)
    }
}

/// Which computers a link may lead to. Somebody with a phone in the house must not get through
/// this computer to what only it can reach.
fn reach(device: Device) -> Reach {
    match device {
        Device::Computer => Reach::Anywhere,
        Device::Phone => Reach::Public,
    }
}

/// A guess for the list, until the content has said it. Never [`Kind::Web`], so that this is
/// said of a link alone for as long as something has not been read in: a link can be tried again.
fn kind_by_name(name: &str) -> Kind {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_deref() {
        Some("pdf") => Kind::Pdf,
        Some("epub") => Kind::Epub,
        Some("docx") => Kind::Word,
        Some("md" | "markdown") => Kind::Markdown,
        _ => Kind::Text,
    }
}

/// Ends when the app has let go of the library, whatever is still waiting then.
fn work(inbox: &Receiver<Job>, shelf: &Weak<Shelf>) {
    while let Ok(Job { id, called, source }) = inbox.recv() {
        let Some(waited_for) = shelf.upgrade().map(|shelf| shelf.look(|library| library.entry(id)).is_ok())
        else {
            return;
        };
        // It was removed before its turn came.
        if !waited_for {
            continue;
        }
        // The readers catch their own; this is for the little around them. Whatever a file
        // does, the next one is still read.
        let read = catch_unwind(AssertUnwindSafe(|| read(source))).unwrap_or_else(|_| {
            Err(Failure { kind: FailureKind::Other, detail: "reading it in was given up".to_string() })
        });
        let Some(shelf) = shelf.upgrade() else { return };
        // The error has nobody to go to. If not even the failure could be written, the entry is
        // marked as failed at the next start.
        let _ = shelf.change(|library| put(library, id, &called, read));
    }
}

fn read(source: Source) -> Result<Contents, Failure> {
    let read = match source {
        Source::File { name, bytes } => {
            let bytes = bytes.take().map_err(|error| Failure {
                kind: FailureKind::Other,
                detail: format!("the file was lost while it waited: {error}"),
            })?;
            // A page that was saved names its site, but it is from the file.
            ingest::from_bytes(bytes, &name).map(|document| ingest::Document { site: None, ..document })
        }
        Source::Link { address, reach } => ingest::from_link(&address, reach),
    };
    read.map(contents).map_err(|error| failure(&error))
}

/// Writes down what came of it.
fn put(
    library: &mut Library,
    id: DocumentId,
    called: &str,
    read: Result<Contents, Failure>,
) -> Result<(), LibraryError> {
    let filled = match read {
        Ok(mut contents) => {
            // Somebody has given it a name of their own meanwhile.
            if library.entry(id)?.title != called {
                contents.title = None;
            }
            library.fill(id, &contents)
        }
        Err(failure) => library.fail(id, &failure),
    };
    match filled {
        Err(error @ LibraryError::Database(_)) => {
            library.fail(id, &Failure { kind: FailureKind::Other, detail: error.to_string() }).map(drop)
        }
        other => other.map(drop),
    }
}

fn contents(document: ingest::Document) -> Contents {
    let mut chapters: Vec<Chapter> = (document.chapters.into_iter())
        .map(|chapter| {
            // A block is a paragraph of the text: it is on one line, with a word in it.
            let headings = (chapter.blocks.iter().enumerate())
                .filter(|(_, block)| matches!(block, ingest::Block::Heading(_)))
                .map(|(paragraph, _)| paragraph)
                .collect();
            Chapter { text: chapter.text(), title: chapter.title, headings, estimated_ms: 0 }
        })
        .collect();
    opened::estimate(&mut chapters);
    Contents {
        title: Some(document.title).filter(|title| !title.is_empty()),
        kind: Some(match document.kind {
            ingest::Kind::Text => Kind::Text,
            ingest::Kind::Markdown => Kind::Markdown,
            ingest::Kind::Epub => Kind::Epub,
            ingest::Kind::Web => Kind::Web,
            ingest::Kind::Word => Kind::Word,
            ingest::Kind::Pdf => Kind::Pdf,
        }),
        source: document.site,
        author: document.author,
        chapters,
    }
}

fn failure(error: &IngestError) -> Failure {
    let kind = match error {
        IngestError::Unsupported(_) => FailureKind::UnknownFile,
        IngestError::Protected(_) => FailureKind::CopyProtected,
        IngestError::Password(_) => FailureKind::Password,
        IngestError::OnlyPictures(_) => FailureKind::PicturesOnly,
        IngestError::NoArticle(_) => FailureKind::NoArticle,
        IngestError::Unreachable(_) => FailureKind::PageUnreachable,
        IngestError::Empty => FailureKind::NoWords,
        IngestError::TooLarge(_) => FailureKind::TooLarge,
        IngestError::Damaged(_) => FailureKind::Other,
    };
    Failure { kind, detail: error.to_string() }
}
