//! The sound for phones, made on this computer a piece at a time.
//!
//! One thread speaks. First comes what somebody waits for, then what each phone will want
//! next, the nearest first. Every sentence goes through the store of kept speech
//! (`readaloud_core::kept`), so that nothing is lost when a piece is given up in the middle, and
//! going back or listening a second time costs nothing.

mod cut;
mod list;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use readaloud_core::kept::{Keeping, Kept};
use readaloud_core::speech::{SpeechEngine, Speed, Stop};
use tokio::sync::watch;

use list::List;
pub use list::{Made, Outline, PieceId};

use super::remembered::PhoneId;
use crate::contract::Problem;
use crate::lock;
use crate::opened::Opened;

/// How many pieces are made ready beyond the one a phone has asked for: one and a half to
/// three minutes of listening. An iPhone with its screen off gives up after ten seconds
/// without a sound.
const AHEAD: usize = 5;
/// Pieces kept in memory whole, for the many small requests a phone makes for one: at most
/// 3 MB each.
const IN_MEMORY: usize = 16;
/// Documents of which the pieces are known, by voice and speed.
const LISTS: usize = 8;
/// While the voices are not ready it looks again after so long.
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// When the engine can say nothing any more, the app has another one speak in its place. A phone that hears
/// of the failure before that asks in vain: so long it is not told.
const ANOTHER_ENGINE_WITHIN: Duration = Duration::from_secs(20);

/// Gives the speech engine as soon as there is one.
pub type Voices = Box<dyn Fn() -> Option<Arc<dyn SpeechEngine>> + Send + Sync>;
/// Gives the store of kept speech.
pub type Store = Box<dyn Fn() -> Arc<Kept> + Send + Sync>;
/// Says what decides how a text is said now: which engine speaks, and such of the person's own words
/// as are in it (`readaloud_core::speech::OwnWords::manner`).
pub type Manner = Box<dyn Fn(&str) -> String + Send + Sync>;

pub struct Pieces {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

struct Shared {
    salt: String,
    manner: Manner,
    state: Mutex<State>,
    /// There may be something to do.
    work: Condvar,
    /// How many pieces have been made. Whoever waits for one looks again when this changes.
    made: watch::Sender<u64>,
}

#[derive(Default)]
struct State {
    /// The last one that was asked for comes first.
    lists: VecDeque<Arc<List>>,
    /// Those somebody waits for, in the order they were asked for.
    awaited: Vec<Asked>,
    /// Where each phone is.
    at: HashMap<PhoneId, (Arc<List>, usize)>,
    /// The last one that was used comes last.
    in_memory: VecDeque<(PieceId, Arc<Made>)>,
    /// The one that is being made.
    making: Option<Making>,
    asked: u64,
    ended: bool,
}

#[derive(Clone)]
struct Making {
    list: Arc<List>,
    at: usize,
    stop: Arc<Stop>,
}

struct Asked {
    number: u64,
    list: Arc<List>,
    at: usize,
}

/// Somebody waits for a piece, for as long as this lives.
struct Waiting {
    shared: Arc<Shared>,
    number: u64,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let mut state = lock(&self.shared.state);
        state.awaited.retain(|asked| asked.number != self.number);
        state.stop_what_is_overtaken();
    }
}

impl Pieces {
    /// Starts the thread. It asks for the store when the first piece is made and not before.
    pub fn start(voices: Voices, store: Store, manner: Manner, salt: String) -> Self {
        let (made, _) = watch::channel(0);
        let shared = Arc::new(Shared {
            salt,
            manner,
            state: Mutex::new(State::default()),
            work: Condvar::new(),
            made,
        });
        let working = shared.clone();
        // Without the thread everything that is asked for is waited for in vain.
        let worker = std::thread::Builder::new()
            .name("pieces".to_string())
            .spawn(move || work(&working, &voices, &store))
            .ok();
        Self { shared, worker }
    }

    /// The pieces of a document, in their order. A piece in which a word is said otherwise than
    /// before has another name, and so has every piece when another engine speaks: the phone may
    /// still have the sound of the old one.
    pub fn list(&self, opened: &Opened, voice: &str, speed: Speed) -> Vec<Outline> {
        // Not while everything is locked: a whole book is gone through.
        let list = Arc::new(List::new(opened, voice, speed, &self.shared.salt, &self.shared.manner));
        if let Some(known) = lock(&self.shared.state).list_like(&list) {
            return known.outlines();
        }
        let mut state = lock(&self.shared.state);
        state.lists.push_front(list.clone());
        state.lists.truncate(LISTS);
        list.outlines()
    }

    /// A piece, as soon as it has been spoken. The next ones are made ready after it. `None`
    /// when there is no such piece.
    pub async fn piece(&self, phone: PhoneId, id: &str) -> Option<Arc<Made>> {
        let mut news = self.shared.made.subscribe();
        let _waiting = self.shared.ask(phone, id)?;
        loop {
            news.borrow_and_update();
            if let Some(made) = lock(&self.shared.state).take_from_memory(id) {
                return Some(made);
            }
            news.changed().await.ok()?;
        }
    }

    /// Nothing more is made ready for this phone.
    pub fn leave(&self, phone: PhoneId) {
        lock(&self.shared.state).at.remove(&phone);
    }

    pub fn leave_all(&self) {
        lock(&self.shared.state).at.clear();
    }
}

impl Drop for Pieces {
    fn drop(&mut self) {
        let mut state = lock(&self.shared.state);
        state.ended = true;
        state.stop_what_is_overtaken();
        drop(state);
        self.shared.work.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Shared {
    fn ask(self: &Arc<Self>, phone: PhoneId, id: &str) -> Option<Waiting> {
        let mut state = lock(&self.state);
        let (row, at) = state.lists.iter().enumerate().find_map(|(row, list)| Some((row, list.find(id)?)))?;
        let list = state.lists.remove(row)?;
        state.lists.push_front(list.clone());
        state.asked += 1;
        let number = state.asked;
        state.at.insert(phone, (list.clone(), at));
        state.awaited.push(Asked { number, list, at });
        state.stop_what_is_overtaken();
        drop(state);
        self.work.notify_all();
        Some(Waiting { shared: self.clone(), number })
    }

    /// Waits until there is a piece to make. `None` at the end.
    fn next(&self, voices: &Voices) -> Option<(Making, Arc<dyn SpeechEngine>)> {
        let mut state = lock(&self.state);
        loop {
            if state.ended {
                return None;
            }
            let job = state.job();
            let engine = job.as_ref().and_then(|_| voices());
            state = match (job, engine) {
                (Some((list, at)), Some(engine)) => {
                    let making = Making { list, at, stop: Arc::default() };
                    state.making = Some(making.clone());
                    return Some((making, engine));
                }
                (Some(_), None) => match self.work.wait_timeout(state, LOOK_AGAIN) {
                    Ok((state, _)) => state,
                    Err(poisoned) => poisoned.into_inner().0,
                },
                (None, _) => self.work.wait(state).unwrap_or_else(std::sync::PoisonError::into_inner),
            };
        }
    }

    fn wait_for_another(&self, voices: &Voices, spoke: &str) {
        let begun = Instant::now();
        while begun.elapsed() < ANOTHER_ENGINE_WITHIN
            && !lock(&self.state).ended
            && voices().is_none_or(|engine| engine.id() == spoke)
        {
            std::thread::sleep(LOOK_AGAIN);
        }
    }

    fn put(&self, list: &List, at: usize, made: Made) {
        list.note_spoken(at);
        if let Some(id) = list.id(at) {
            lock(&self.state).put_into_memory(id.clone(), Arc::new(made));
        }
        self.made.send_modify(|count| *count += 1);
    }
}

impl State {
    /// One that is there already, with what is known of its pieces.
    fn list_like(&mut self, list: &List) -> Option<Arc<List>> {
        let at = self.lists.iter().position(|known| known.is_like(list))?;
        let list = self.lists.remove(at)?;
        self.lists.push_front(list.clone());
        Some(list)
    }

    fn is_in_memory(&self, id: &str) -> bool {
        self.in_memory.iter().any(|(known, _)| known == id)
    }

    fn take_from_memory(&mut self, id: &str) -> Option<Arc<Made>> {
        let at = self.in_memory.iter().position(|(known, _)| known == id)?;
        let (id, made) = self.in_memory.remove(at)?;
        self.in_memory.push_back((id, made.clone()));
        Some(made)
    }

    fn put_into_memory(&mut self, id: PieceId, made: Arc<Made>) {
        self.in_memory.retain(|(known, _)| *known != id);
        self.in_memory.push_back((id, made));
        if self.in_memory.len() > IN_MEMORY {
            self.in_memory.pop_front();
        }
    }

    fn awaited(&self) -> impl Iterator<Item = &Asked> {
        self.awaited.iter().filter(|asked| asked.list.id(asked.at).is_some_and(|id| !self.is_in_memory(id)))
    }

    /// What is to be made next.
    fn job(&self) -> Option<(Arc<List>, usize)> {
        if let Some(asked) = self.awaited().next() {
            return Some((asked.list.clone(), asked.at));
        }
        (0..=AHEAD).find_map(|step| {
            let next = |(list, at): &(Arc<List>, usize)| {
                let at = at + step;
                list.is_unspoken(at).then(|| (list.clone(), at))
            };
            self.at.values().find_map(next)
        })
    }

    /// Has the piece that is being made left off, in the middle of a sentence too, if the app
    /// is closing, or if somebody waits for another one and nobody for this. To be called
    /// whenever that may have changed.
    fn stop_what_is_overtaken(&self) {
        let Some(Making { list, at, stop }) = &self.making else { return };
        let is_it = |asked: &Asked| asked.at == *at && Arc::ptr_eq(&asked.list, list);
        if self.ended || (self.awaited().next().is_some() && !self.awaited().any(is_it)) {
            stop.ask();
        }
    }
}

fn work(shared: &Shared, voices: &Voices, store: &Store) {
    while let Some((Making { list, at, stop }, engine)) = shared.next(voices) {
        let spoke = engine.id().to_string();
        let engine = Keeping::new(engine, store());
        // Whatever goes wrong over one piece, the next one is still made.
        let made = catch_unwind(AssertUnwindSafe(|| list.make(at, &engine, &stop)))
            .unwrap_or_else(|_| Some(Made::failed(Problem::other("speaking it was given up"))));
        if let Some(made) = made {
            if made.needs_another_engine() {
                shared.wait_for_another(voices, &spoke);
            }
            shared.put(&list, at, made);
        }
    }
}
