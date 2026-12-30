//! The library as the session holds it: opened from its file, or stood in for by one in
//! memory when the file cannot be used, and every change of it told to the window.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use readaloud_library::{DocumentId, Library, LibraryError, Opened, Place};

use crate::contract::{self, Event, Problem, ProblemKind, Tell};
use crate::lock;

/// While somebody listens, the list changes with every sentence, and only by how much is
/// left. The window hears of that this often at most.
const PROGRESS_EVERY: Duration = Duration::from_secs(5);

/// Where the library is kept.
#[derive(Debug, Clone)]
pub enum LibraryPlace {
    File(PathBuf),
    /// Nowhere: for the app's check of itself, which must leave a person's library alone.
    Memory,
}

/// Something about the list has changed.
enum News {
    /// Something a person did, or waits for.
    Now,
    /// Only how far somebody has listened.
    Progress,
}

pub struct Shelf {
    kept: Arc<Kept>,
    /// `None` only while it is being dropped.
    news: Option<Sender<News>>,
    /// Sends the window every list.
    teller: Option<JoinHandle<()>>,
}

struct Kept {
    library: Mutex<Library>,
    /// What was wrong with the file when the app started.
    problem: Option<Problem>,
    /// Why the listener's place could not be saved the last time, until it is saved again.
    unsaved: Mutex<Option<Problem>>,
}

impl Shelf {
    /// A file that cannot be used is left alone, and the app goes on without it: what is
    /// added then can be listened to, and is gone when the app is closed. The window is
    /// told why ([`contract::Library`]).
    pub fn open(place: &LibraryPlace, tell: Tell) -> Result<Self, LibraryError> {
        let (library, problem) = match place {
            LibraryPlace::Memory => (Library::in_memory()?, None),
            LibraryPlace::File(path) => match Library::open(path) {
                Ok(Opened { library, set_aside: None }) => (library, None),
                Ok(Opened { library, set_aside: Some(kept) }) => {
                    let detail = format!("the damaged library was kept as {}", kept.display());
                    (library, Some(Problem { kind: ProblemKind::LibraryDamaged, detail }))
                }
                Err(error) => (Library::in_memory()?, Some((&error).into())),
            },
        };
        let kept = Arc::new(Kept { library: Mutex::new(library), problem, unsaved: Mutex::new(None) });
        let (news, inbox) = channel();
        let told = kept.clone();
        // One thread sends every list, so that an older one can never arrive after a newer.
        // Without the thread the window would only see a change when it asks.
        let teller = std::thread::Builder::new()
            .name("library".to_string())
            .spawn(move || {
                pass_on(&inbox, PROGRESS_EVERY, || {
                    if let Ok(library) = told.list() {
                        tell(Event::Library(library));
                    }
                });
            })
            .ok();
        Ok(Self { kept, news: Some(news), teller })
    }

    pub fn list(&self) -> Result<contract::Library, Problem> {
        self.kept.list().map_err(|error| (&error).into())
    }

    /// Looks something up.
    pub fn look<T>(&self, look: impl FnOnce(&Library) -> Result<T, LibraryError>) -> Result<T, Problem> {
        look(&lock(&self.kept.library)).map_err(|error| (&error).into())
    }

    /// Changes something, and has the window told of it.
    pub fn change<T>(
        &self,
        change: impl FnOnce(&mut Library) -> Result<T, LibraryError>,
    ) -> Result<T, Problem> {
        let changed = change(&mut lock(&self.kept.library));
        self.say(News::Now);
        changed.map_err(|error| (&error).into())
    }

    /// Changes something that is not in the list, so that there is nothing to tell.
    pub fn note<T>(
        &self,
        change: impl FnOnce(&mut Library) -> Result<T, LibraryError>,
    ) -> Result<T, LibraryError> {
        change(&mut lock(&self.kept.library))
    }

    /// Saves where the listener is.
    pub fn save_place(&self, id: DocumentId, place: &Place) {
        let saved = lock(&self.kept.library).save_place(id, place);
        self.saved(saved, News::Progress);
    }

    /// Notes that a document has been heard to its end.
    pub fn finish(&self, id: DocumentId) {
        let saved = lock(&self.kept.library).finish(id);
        self.saved(saved, News::Now);
    }

    /// Nobody asked for these to be saved, so nobody can be handed the error: it stands in
    /// the list until the next one is saved.
    fn saved(&self, saved: Result<(), LibraryError>, news: News) {
        *lock(&self.kept.unsaved) = match saved {
            // It was removed while it was read.
            Ok(()) | Err(LibraryError::NoSuchDocument(_)) => None,
            Err(error) => Some((&error).into()),
        };
        self.say(news);
    }

    fn say(&self, news: News) {
        if let Some(teller) = &self.news {
            // It is gone only when it could not be started.
            let _ = teller.send(news);
        }
    }
}

impl Drop for Shelf {
    /// The file is closed when this returns.
    fn drop(&mut self) {
        drop(self.news.take());
        if let Some(teller) = self.teller.take() {
            let _ = teller.join();
        }
    }
}

impl Kept {
    fn list(&self) -> Result<contract::Library, LibraryError> {
        let library = lock(&self.library);
        Ok(contract::Library {
            entries: library.entries()?.into_iter().map(contract::Entry::from).collect(),
            last_opened: library.last_opened()?,
            problem: self.problem.clone().or_else(|| lock(&self.unsaved).clone()),
        })
    }
}

/// Calls `send` for the news that comes in: at once for what a person did, and for mere
/// progress when the last list is `every` old. Ends when nobody can send any more.
fn pass_on(inbox: &Receiver<News>, every: Duration, send: impl Fn()) {
    let mut last: Option<Instant> = None;
    while let Ok(mut news) = inbox.recv() {
        while matches!(news, News::Progress) {
            let wait = last.map_or(Duration::ZERO, |last| every.saturating_sub(last.elapsed()));
            match inbox.recv_timeout(wait) {
                Ok(next) => news = next,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        // The list that is sent now has in it whatever these were about.
        while inbox.try_recv().is_ok() {}
        send();
        last = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn progress_is_told_now_and_then_and_what_a_person_does_at_once() {
        let sent = Arc::new(AtomicUsize::new(0));
        let (news, inbox) = channel();
        let count = sent.clone();
        let (told, heard) = channel();
        let thread = std::thread::spawn(move || {
            pass_on(&inbox, Duration::from_secs(3600), || {
                count.fetch_add(1, Ordering::SeqCst);
                let _ = told.send(());
            });
        });
        let patience = Duration::from_secs(20);
        news.send(News::Progress).unwrap();
        heard.recv_timeout(patience).expect("the first is told at once");
        for _ in 0..50 {
            news.send(News::Progress).unwrap();
        }
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(sent.load(Ordering::SeqCst), 1, "the next is an hour away");
        news.send(News::Now).unwrap();
        heard.recv_timeout(patience).expect("this does not wait");
        drop(news);
        thread.join().unwrap();
        assert_eq!(sent.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn progress_that_had_to_wait_is_told_in_the_end() {
        let (news, inbox) = channel();
        let (told, heard) = channel();
        std::thread::spawn(move || {
            pass_on(&inbox, Duration::from_millis(50), || {
                let _ = told.send(());
            });
        });
        for _ in 0..2 {
            news.send(News::Progress).unwrap();
            heard.recv_timeout(Duration::from_secs(20)).expect("it is told");
        }
    }
}
