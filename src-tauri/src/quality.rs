//! The levels of voice quality on this computer: which of them are here, which one speaks, how
//! well this computer keeps up with each, and getting and removing them.
//!
//! What a level is, `readaloud_core::levels` says. Whatever has to happen in the rest of the app when
//! another one is to speak is in `session`.

#[cfg(test)]
pub(crate) mod tests;
mod waits;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use readaloud_core::levels::{self, Given, Keeps, Level, STANDARD, Share, sensible_threads};
use readaloud_core::models::{self, FetchError, Go};
use readaloud_core::speech::{SpeechEngine, SpeechError};
use readaloud_core::turns::Turns;
use readaloud_player::Status;

use crate::contract::{self, Event, LevelState, Problem, ProblemKind, Tell};
use crate::session::{DOWNLOAD_TRIES, PROGRESS_EVERY};
use crate::{lock, memory};
use waits::Waits;

/// So long at most until an engine is closed that nobody wants any more.
const LEAVES_OFF: Duration = Duration::from_secs(10);

pub struct Quality {
    levels: Vec<Level>,
    /// The folder that the files of all levels are kept in.
    files: PathBuf,
    /// ONNX Runtime's library file.
    library: PathBuf,
    turns: Arc<Turns>,
    tell: Tell,
    state: Mutex<State>,
    /// One is fetched at a time.
    fetching: Mutex<()>,
    /// Those that somebody has open: what is listened to, and what is saved in another level.
    open: Mutex<HashMap<&'static str, Weak<dyn SpeechEngine>>>,
}

struct State {
    using: &'static str,
    /// The one that is to speak as soon as it is here and open.
    next: Option<&'static str>,
    got: HashMap<&'static str, Got>,
    waits: Waits,
    /// What the window was told last about going back.
    go_back_to: Option<&'static str>,
}

/// How much there is of a level.
enum Got {
    Nothing,
    Fetching { done: u64, stop: Arc<AtomicBool> },
    Part { done: u64, problem: Option<Problem> },
    All,
}

impl Quality {
    /// `chosen` speaks, if it is here, and otherwise the standard one.
    pub fn start(
        levels: Vec<Level>,
        chosen: &str,
        (files, library): (PathBuf, PathBuf),
        turns: Arc<Turns>,
        tell: Tell,
    ) -> Self {
        let got = |level: &Level| match level.arrived(&files) {
            _ if level.is_here(&files) => Got::All,
            0 => Got::Nothing,
            done => Got::Part { done, problem: None },
        };
        let got: HashMap<_, _> = levels.iter().map(|level| (level.id, got(level))).collect();
        let is_chosen = |level: &&Level| level.id == chosen && matches!(got.get(level.id), Some(Got::All));
        let using = levels.iter().find(is_chosen).map_or(STANDARD, |level| level.id);
        let state = State { using, next: None, got, waits: Waits::default(), go_back_to: None };
        Self {
            levels,
            files,
            library,
            turns,
            tell,
            state: Mutex::new(state),
            fetching: Mutex::new(()),
            open: Mutex::new(HashMap::new()),
        }
    }

    pub fn level(&self, id: &str) -> Result<&Level, Problem> {
        let known = self.levels.iter().find(|level| level.id == id);
        known.ok_or_else(|| Problem::other(format!("there is no voice quality {id}")))
    }

    /// The one that every install has.
    pub fn standard(&self) -> &Level {
        &self.levels[0]
    }

    /// It has been fetched, or a file of it was thrown away.
    pub fn look_for_standard(&self) {
        let standard = self.standard();
        let got = if standard.is_here(&self.files) { Got::All } else { Got::Nothing };
        lock(&self.state).got.insert(standard.id, got);
    }

    /// The one that speaks, or will when the voices are open.
    pub fn using(&self) -> &Level {
        let using = lock(&self.state).using;
        self.level(using).unwrap_or_else(|_| self.standard())
    }

    pub fn told(&self) -> contract::Quality {
        self.shown(&lock(&self.state))
    }

    fn shown(&self, state: &State) -> contract::Quality {
        let shown = |level: &Level| contract::Level {
            id: level.id,
            bytes: level.bytes(),
            marks_words: level.tells_words,
            keeps_up: self.share(level.id).map(|share| share.fit(level.cost).into()),
            state: match state.got.get(level.id) {
                None | Some(Got::Nothing) => LevelState::Absent,
                Some(Got::Fetching { done, .. }) => LevelState::Fetching { done_bytes: *done },
                Some(Got::Part { done, problem }) => {
                    LevelState::Stopped { done_bytes: *done, problem: problem.clone() }
                }
                Some(Got::All) => LevelState::Here,
            },
        };
        contract::Quality {
            levels: self.levels.iter().map(shown).collect(),
            using: state.using,
            next: state.next,
            go_back_to: state.go_back_to,
        }
    }

    /// Under the lock, so that the window never hears of an older state after a newer.
    fn say(&self, state: &State) {
        (self.tell)(Event::Quality(self.shown(state)));
    }

    /// For when it may have been learned how fast this computer is.
    pub fn say_again(&self) {
        self.say(&lock(&self.state));
    }

    /// How long this computer works on what a level says, of the time that it is listened to.
    pub fn share(&self, id: &str) -> Option<Share> {
        let level = self.level(id).ok()?;
        levels::share(&self.levels, level, |engine| self.turns.pace(engine))
    }

    /// What the engine of a level calls itself, whether or not it is open.
    pub fn engine_id(&self, id: &str) -> String {
        self.level(id).map_or_else(|_| id.to_string(), |level| level.engine.clone())
    }

    /// The level that has spoken with an engine of this name.
    pub fn level_of(&self, engine: &str) -> Option<&'static str> {
        self.levels.iter().find(|level| level.engine == engine).map(|level| level.id)
    }

    /// The engine of a level that is here. It is opened once, for whoever asks for it, and closed
    /// when nobody has it any more.
    pub fn engine(&self, id: &str) -> Result<Arc<dyn SpeechEngine>, SpeechError> {
        let level = self.level(id).map_err(|problem| SpeechError::Model(problem.detail))?;
        let mut open = lock(&self.open);
        if let Some(engine) = open.get(level.id).and_then(Weak::upgrade) {
            return Ok(engine);
        }
        let given = Given { files: &self.files, library: &self.library, threads: sensible_threads() };
        let engine = (level.open)(&given)?;
        open.insert(level.id, Arc::downgrade(&engine));
        Ok(engine)
    }

    /// Gives back the memory of an engine that does not speak any more, once nobody has it: whoever
    /// was in the middle of a sentence leaves off in a moment. Not where something is saved with it,
    /// which can take hours: whoever does that sees to it then. Returns at once.
    pub fn let_go(&self, id: &str) {
        let Some(engine) = lock(&self.open).get(id).cloned() else { return };
        // Without a thread for it, it stays with the program until the next time.
        let _ = std::thread::Builder::new().name("letting go".to_string()).spawn(move || {
            let begun = Instant::now();
            while engine.strong_count() > 0 {
                if begun.elapsed() > LEAVES_OFF {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            memory::give_back();
        });
    }

    /// Takes this one for the engine of the level that speaks.
    pub fn adopt(&self, engine: &Arc<dyn SpeechEngine>) {
        lock(&self.open).insert(self.using().id, Arc::downgrade(engine));
    }

    /// Notes that a level is to speak. Whether there is something to be done for that: it is to be
    /// fetched, or opened. Not when it speaks already, or somebody is at it.
    pub fn want(&self, level: &Level) -> bool {
        let mut state = lock(&self.state);
        let is_new = if state.using == level.id {
            // Whatever is fetched goes on, and does not take its place any more.
            state.next = None;
            false
        } else {
            let is_next = state.next.replace(level.id) == Some(level.id);
            match state.got.get(level.id) {
                Some(Got::Fetching { .. }) => false,
                Some(Got::All) => !is_next,
                _ => {
                    let done = level.arrived(&self.files);
                    state.got.insert(level.id, Got::Fetching { done, stop: Arc::default() });
                    true
                }
            }
        };
        self.say(&state);
        is_new
    }

    /// Fetches a level that is [wanted](Self::want), after those that were before it. Whether it is
    /// here, and still to speak.
    pub fn fetch(&self, id: &str) -> bool {
        let Ok(level) = self.level(id) else { return false };
        let stop = match lock(&self.state).got.get(level.id) {
            Some(Got::All) => None,
            Some(Got::Fetching { stop, .. }) => Some(stop.clone()),
            _ => return false,
        };
        let fetched = stop.map_or(Ok(()), |stop| {
            let _turn = lock(&self.fetching);
            let mut told = Instant::now();
            models::fetch_all(&level.assets, &self.files, DOWNLOAD_TRIES, &mut |done, total| {
                let mut state = lock(&self.state);
                if stop.load(Ordering::SeqCst) {
                    return Go::Stop;
                }
                if told.elapsed() >= PROGRESS_EVERY || done == total {
                    told = Instant::now();
                    state.got.insert(level.id, Got::Fetching { done, stop: stop.clone() });
                    self.say(&state);
                }
                Go::On
            })
        });
        let mut state = lock(&self.state);
        if matches!(fetched, Err(FetchError::Stopped)) {
            // Whoever stopped it has said already what is to become of it.
            return false;
        }
        match fetched {
            Ok(()) => {
                state.got.insert(level.id, Got::All);
            }
            Err(error) => {
                self.put_part(&mut state, level, Some(Problem::from(&error)));
            }
        }
        self.say(&state);
        state.next == Some(level.id)
    }

    /// It is not whole: what there is of it stays, and it is not to speak.
    fn put_part(&self, state: &mut State, level: &Level, problem: Option<Problem>) {
        let done = level.arrived(&self.files);
        let got = if done == 0 && problem.is_none() { Got::Nothing } else { Got::Part { done, problem } };
        state.got.insert(level.id, got);
        if state.next == Some(level.id) {
            state.next = None;
        }
    }

    /// Leaves off fetching a level. What has arrived stays.
    pub fn stop(&self, id: &str) {
        let Ok(level) = self.level(id) else { return };
        let mut state = lock(&self.state);
        if let Some(Got::Fetching { stop, .. }) = state.got.get(level.id) {
            stop.store(true, Ordering::SeqCst);
            self.put_part(&mut state, level, None);
            self.say(&state);
        }
    }

    pub fn is_next(&self, id: &str) -> bool {
        lock(&self.state).next == Some(id)
    }

    /// This level speaks from now on. The window is not told yet: its engine has to be given to
    /// whoever speaks before anybody asks for something of it.
    pub fn use_now(&self, id: &str) {
        let Ok(level) = self.level(id) else { return };
        let mut state = lock(&self.state);
        state.using = level.id;
        state.next = state.next.filter(|next| *next != level.id);
        state.waits = Waits::default();
        state.go_back_to = None;
    }

    /// A level that is here could not be opened. A file of it that is not what it should be is
    /// thrown away: it would be found "already there" at every new try.
    pub fn could_not_open(&self, id: &str, error: &SpeechError) {
        let Ok(level) = self.level(id) else { return };
        let is_damaged = threw_away(error);
        let kind = if is_damaged { ProblemKind::Damaged } else { ProblemKind::Other };
        let mut state = lock(&self.state);
        self.put_part(&mut state, level, Some(Problem { kind, detail: error.to_string() }));
        self.say(&state);
    }

    /// Gives back the room that a level takes. Not of the one that speaks, nor of the standard one.
    pub fn remove(&self, id: &str) -> Result<(), Problem> {
        let level = self.level(id)?;
        let mut state = lock(&self.state);
        if level.id == STANDARD || level.id == state.using || state.next == Some(level.id) {
            return Err(Problem::other(format!("{id} is in use")));
        }
        if let Some(Got::Fetching { .. }) = state.got.get(level.id) {
            return Err(Problem::other(format!("{id} is being fetched")));
        }
        let removed = models::remove(&level.assets, &self.files);
        match &removed {
            Ok(()) => {
                state.got.insert(level.id, Got::Nothing);
            }
            Err(_) if level.is_here(&self.files) => {}
            Err(_) => self.put_part(&mut state, level, None),
        }
        self.say(&state);
        removed.map_err(Problem::other)
    }

    /// Something was asked for, and is waited for: that is no sign of a level that is too slow.
    pub fn asked(&self) {
        lock(&self.state).waits.asked();
    }

    /// Takes what the player reports, and tells the window when the level that speaks does not keep
    /// up and another one that is here would.
    pub fn hear(&self, status: &Status) {
        let mut state = lock(&self.state);
        state.waits.hear(status, Instant::now());
        let go_back_to = if state.waits.are_many() { self.one_that_keeps_up(&state) } else { None };
        if go_back_to != state.go_back_to {
            state.go_back_to = go_back_to;
            self.say(&state);
        }
    }

    /// The person knows, and stays with the level that speaks.
    pub fn stay(&self) {
        let mut state = lock(&self.state);
        state.waits.never_mind();
        state.go_back_to = None;
        self.say(&state);
    }

    /// The best of those that ask less of the computer. None when the one that speaks has time to
    /// spare: then something else has held it up.
    fn one_that_keeps_up(&self, state: &State) -> Option<&'static str> {
        let fit = |level: &Level| Some(self.share(level.id)?.fit(level.cost).normal);
        let using = self.levels.iter().position(|level| level.id == state.using)?;
        if fit(&self.levels[using])? == Keeps::Well {
            return None;
        }
        let is_here = |level: &&Level| matches!(state.got.get(level.id), Some(Got::All));
        let cost = |level: &Level| level.cost.beside_standard;
        (self.levels[..using].iter().rev().filter(is_here))
            .filter(|level| cost(level) < cost(&self.levels[using]))
            .find(|level| fit(level).is_some_and(|keeps| keeps > Keeps::Not))
            .map(|level| level.id)
    }
}

/// Removes the file that an engine could not be opened with, if it was one of its own.
pub fn threw_away(error: &SpeechError) -> bool {
    match error {
        SpeechError::ModelFile { path, .. } | SpeechError::VoiceFile { path, .. } => {
            std::fs::remove_file(path).is_ok()
        }
        _ => false,
    }
}
