//! The levels, on the screen the sets of voices, on this computer: which of them are here, which one speaks, how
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
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use readaloud_core::levels::{
    self, Given, Keeps, Level, Needs, News, OnNews, STANDARD, Share, sensible_threads,
};
use readaloud_core::models::{self, FetchError, Go};
use readaloud_core::speech::{OwnWords, SpeechEngine, SpeechError};
use readaloud_core::turns::Turns;
use readaloud_player::Status;
use readaloud_voices::Card;
use readaloud_voices::cards::{self, Suits, WhyNot};

use crate::contract::{self, CardFit, Event, GettingReady, LevelState, Problem, ProblemKind, StandsIn, Tell};
use crate::session::{DOWNLOAD_TRIES, PROGRESS_EVERY};
use crate::{lock, memory};
use waits::Waits;

/// So long at most until an engine is closed that nobody wants any more.
const LEAVES_OFF: Duration = Duration::from_secs(10);
/// And so long after that until it has been taken apart: an engine is some hundred megabytes.
const TAKEN_APART: Duration = Duration::from_millis(500);

/// What the engine of a level tells of itself, with the level's id. It is heard on a thread of its own:
/// the engine is in the middle of something, and somebody waits for it.
pub type NewsOf = (&'static str, News);
/// Looks which graphics cards there are.
pub type LookForCards = Box<dyn Fn() -> Result<Vec<Card>, WhyNot> + Send + Sync>;

/// Where Quality hears of what is outside of it.
pub struct Outside {
    pub cards: LookForCards,
    pub news: Sender<NewsOf>,
}

pub struct Quality {
    levels: Vec<Level>,
    /// The folder that the files of all levels are kept in.
    files: PathBuf,
    /// ONNX Runtime's library file.
    library: PathBuf,
    /// What every level that is opened says by the person's own list.
    own_words: Arc<OwnWords>,
    turns: Arc<Turns>,
    tell: Tell,
    look_for_cards: LookForCards,
    news: Mutex<Sender<NewsOf>>,
    state: Mutex<State>,
    /// One is fetched at a time.
    fetching: Mutex<()>,
    /// Those that somebody has open: what is listened to, and what is saved in another level.
    open: Mutex<HashMap<&'static str, Weak<dyn SpeechEngine>>>,
}

struct State {
    using: &'static str,
    /// The voices that the person has chosen, the last one first.
    chosen: Vec<String>,
    /// The one that is to speak as soon as it is here and open.
    next: Option<&'static str>,
    got: HashMap<&'static str, Got>,
    waits: Waits,
    /// What the window was told last about going back.
    go_back_to: Option<&'static str>,
    /// The graphics cards that there were when somebody looked last.
    cards: Option<Result<Vec<Card>, WhyNot>>,
    getting_ready: Option<GettingReady>,
    stands_in: Option<StandsIn>,
}

/// How much there is of a level.
enum Got {
    Nothing,
    Fetching { done: u64, stop: Arc<AtomicBool> },
    Part { done: u64, problem: Option<Problem> },
    All,
}

impl Quality {
    /// The level `chosen` speaks, if it is here, and otherwise the standard one; in the last of the
    /// `voices` that it has.
    pub fn start(
        levels: Vec<Level>,
        (chosen, voices): (&str, Vec<String>),
        (files, library): (PathBuf, PathBuf),
        own_words: Arc<OwnWords>,
        turns: Arc<Turns>,
        tell: Tell,
        outside: Outside,
    ) -> Self {
        let got = |level: &Level| match level.arrived(&files) {
            _ if level.is_here(&files) => Got::All,
            0 => Got::Nothing,
            done => Got::Part { done, problem: None },
        };
        let got: HashMap<_, _> = levels.iter().map(|level| (level.id, got(level))).collect();
        let is_chosen = |level: &&Level| level.id == chosen && matches!(got.get(level.id), Some(Got::All));
        let using = levels.iter().find(is_chosen).map_or(STANDARD, |level| level.id);
        let state = State {
            using,
            chosen: voices,
            next: None,
            got,
            waits: Waits::default(),
            go_back_to: None,
            cards: None,
            getting_ready: None,
            stands_in: None,
        };
        Self {
            levels,
            files,
            library,
            own_words,
            turns,
            tell,
            look_for_cards: outside.cards,
            news: Mutex::new(outside.news),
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

    pub fn has_voice(&self, id: &str) -> bool {
        self.levels.iter().flat_map(|level| &level.voices).any(|voice| voice.id == id)
    }

    /// The voice that reads in this level, or would.
    pub fn voice_in(&self, level: &Level) -> String {
        self.reads_in(level, &lock(&self.state))
    }

    fn reads_in(&self, level: &Level, state: &State) -> String {
        let voice = levels::voice_for(&self.levels, level, &state.chosen);
        voice.map_or_else(String::new, |voice| voice.id.clone())
    }

    /// The voice that reads in the level that speaks to somebody who has chosen these, the last one first.
    pub fn voice_among(&self, chosen: &[String]) -> String {
        let voice = levels::voice_for(&self.levels, self.using(), chosen);
        voice.map_or_else(String::new, |voice| voice.id.clone())
    }

    /// The person has chosen another voice: these are all of them, the last one first.
    pub fn chose(&self, voices: Vec<String>) {
        let mut state = lock(&self.state);
        state.chosen = voices;
        self.say(&state);
    }

    pub fn told(&self) -> contract::Quality {
        self.shown(&lock(&self.state))
    }

    fn shown(&self, state: &State) -> contract::Quality {
        let shown = |level: &Level| contract::Level {
            id: level.id,
            bytes: level.bytes(),
            voices: level.voices.iter().map(contract::Voice::from).collect(),
            voice: self.reads_in(level, state),
            marks_words: level.tells_words,
            keeps_up: self.share(level.id).map(|share| share.fit(level.cost).into()),
            card: Self::card_fit(level, state),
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
            getting_ready: state.getting_ready,
            stands_in: state.stands_in.clone(),
        }
    }

    fn card_fit(level: &Level, state: &State) -> Option<CardFit> {
        let Needs::Card { memory_mb } = level.needs else { return None };
        Some(match &state.cards {
            None => CardFit::Looking,
            Some(Ok(cards)) => CardFit::new(cards::suits(cards, memory_mb), memory_mb),
            Some(Err(why)) => CardFit::new(Suits::No(*why), memory_mb),
        })
    }

    /// Looks which graphics cards there are, for those levels that need one, and tells the window. That can
    /// take a while.
    pub fn look_for_cards(&self) {
        if self.levels.iter().all(|level| level.needs == Needs::Processor) {
            return;
        }
        let cards = (self.look_for_cards)();
        let mut state = lock(&self.state);
        state.cards = Some(cards);
        self.say(&state);
    }

    /// Why this level cannot be had on this computer, if it is known that it cannot.
    pub fn cannot_be_had(&self, level: &Level) -> Option<Problem> {
        match Self::card_fit(level, &lock(&self.state)) {
            Some(CardFit::No { why, .. }) => {
                let kind = if why == "cannot-start" { ProblemKind::CardTrouble } else { ProblemKind::NoCard };
                Some(Problem { kind, detail: format!("{} needs a graphics card: {why}", level.id) })
            }
            _ => None,
        }
    }

    /// Its voices are being got ready, for the first time on this computer or once more; or they are.
    pub fn is_getting_ready(&self, id: &'static str, first: Option<bool>) {
        let mut state = lock(&self.state);
        // One with which something is only saved is nobody's to wait for.
        let is_waited_for = state.using == id || state.next == Some(id);
        match first {
            Some(first) if is_waited_for => state.getting_ready = Some(GettingReady { level: id, first }),
            None if state.getting_ready.is_some_and(|ready| ready.level == id) => state.getting_ready = None,
            _ => return,
        }
        self.say(&state);
    }

    /// The first one speaks in place of this one, which cannot. It is still the one that was chosen.
    pub fn stand_in(&self, id: &'static str, problem: Problem) {
        self.use_now(STANDARD);
        lock(&self.state).stands_in = Some(StandsIn { level: id, problem });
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
        let (news, id) = (Mutex::new(lock(&self.news).clone()), level.id);
        // Nobody listens any more when the app is closing.
        let news: OnNews = Arc::new(move |one| drop(lock(&news).send((id, one))));
        let given = Given {
            files: &self.files,
            library: &self.library,
            threads: sensible_threads(),
            own_words: &self.own_words,
            news: &news,
        };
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
            // Nobody has it now, but whoever had it last may still be at taking it apart.
            std::thread::sleep(TAKEN_APART);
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
        state.getting_ready = None;
        state.stands_in = None;
    }

    /// A level that is here could not be opened. If a file of it is not what it should be, it is
    /// thrown away: it would be found "already there" at every new try. Where the graphics card is the
    /// reason, its files were not even looked at.
    pub fn could_not_open(&self, id: &str, error: &SpeechError) -> Problem {
        let Ok(level) = self.level(id) else { return Problem::other(error) };
        let mut problem = Problem::from(error);
        if problem.kind == ProblemKind::Other && models::throw_away_damaged(&level.assets, &self.files) {
            problem.kind = ProblemKind::Damaged;
        }
        let mut state = lock(&self.state);
        state.getting_ready = None;
        // Whoever has pressed "Try again" beside the player sees there what came of it.
        if let Some(stands_in) = state.stands_in.as_mut().filter(|stands_in| stands_in.level == level.id) {
            stands_in.problem = problem.clone();
        }
        self.put_part(&mut state, level, Some(problem.clone()));
        self.say(&state);
        problem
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
        if state.stands_in.take().is_none() {
            state.waits.never_mind();
        }
        state.go_back_to = None;
        self.say(&state);
    }

    /// Another one that this computer keeps up with, of those that ask less of it: with the same voices if
    /// there is such a one, and else the first in the list. None when the one that speaks has time to
    /// spare: then something else has held it up. A graphics card that is too slow says nothing of the
    /// processor, and the first one suits every computer.
    fn one_that_keeps_up(&self, state: &State) -> Option<&'static str> {
        let share = |level: &Level| self.share(level.id);
        let using = self.level(state.using).ok()?;
        let of_time = share(using)?;
        if of_time.fit(using.cost).normal == Keeps::Well {
            return None;
        }
        let is_on_a_card = using.needs != Needs::Processor;
        let would_do = |level: &&Level| {
            matches!(state.got.get(level.id), Some(Got::All))
                && match share(level) {
                    Some(share) => {
                        share.of_time < of_time.of_time && share.fit(level.cost).normal > Keeps::Not
                    }
                    None => is_on_a_card && level.id == STANDARD,
                }
        };
        let ones: Vec<&Level> = self.levels.iter().filter(would_do).collect();
        let alike = ones.iter().find(|level| level.voices == using.voices);
        alike.or(ones.first()).map(|level| level.id)
    }

    #[cfg(test)]
    pub(crate) fn way_back(&self) -> Option<&'static str> {
        self.one_that_keeps_up(&lock(&self.state))
    }
}
