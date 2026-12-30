//! The voices of one voice file as a [`SpeechEngine`], for the app: it is asked for one sentence at a time as
//! every other, and has several said in one go, since both engines read better so.
//!
//! - **What is said in one go** is the sentence that was asked for with those after it in its paragraph
//!   (`feeding`). It is a [`Run`]. A thread of its own collects the sound as the helper makes it, and each
//!   sentence is taken out of that when it is asked for, or as far as it is there for somebody who waits.
//! - **One run is made at a time**, whoever asks: the player, a phone, a document that is being saved. A
//!   sentence that is in none of the last runs begins another, and what is still being made is left off, but
//!   not while somebody is in the middle of a sentence of it.
//! - **Words that were left out**, which happens to Ming, are noticed: there is no time for them in the sound. If
//!   nothing of the sentence was heard yet, it is said again in another way.
//! - **The helper** has the card's memory only while it is needed. It is started for the first sentence, and
//!   ends when nothing has been made for a while. That takes seconds, and is told ([`News`]).

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use readaloud_core::levels::{News, OnNews};
use readaloud_core::pace::Pace;
use readaloud_core::speech::kokoro::Fallbacks;
use readaloud_core::speech::{
    self, Finish, InWords, Lacks, OwnWords, Piece, Speaking, SpeechEngine, SpeechError, Speed, Stop,
    Utterance, speak_unless_stopped, spelled,
};
use readaloud_core::text::estimated_ms;
use readaloud_word_times::{Said, WordTimes};

use crate::run::{Broken, InOneGo, LOOK_AGAIN, Look, Run, Sentence, left_out};
use crate::{
    Card, CardKind, EngineKind, Failure, Patience, Program, SAMPLE_RATE, Speaker, Voice, VoiceFile,
    VoicesError, cards, feeding,
};

/// Everything that is particular to one set of voices.
#[derive(Debug, Clone)]
pub struct Set {
    /// What the engine calls itself.
    pub id: String,
    pub engine: EngineKind,
    /// The voice file, by its name in [`Program::voices`].
    pub file: String,
    /// What it takes of a card's memory, at most.
    pub memory_mb: u64,
    pub voices: Vec<OneVoice>,
}

#[derive(Debug, Clone)]
pub struct OneVoice {
    pub voice: speech::Voice,
    pub from: crate::VoiceSource,
    /// How much louder it is to be made to be as loud as every other, in decibels.
    pub gain: f32,
}

/// The helper ends when nothing has been made for so long.
pub const REST_AFTER: Duration = Duration::from_secs(600);
/// So many runs are kept, the last ones: a jump back, or another speed, has the sentence there.
const RUNS: usize = 3;
/// Somebody who may wait no longer than this waits now, and hears the sentence as soon as it can be begun.
const HURRY: Duration = Duration::from_millis(1500);
/// No piece is shorter than this when it is heard: the next one is made meanwhile. It is a little less than
/// with the engines that run on the processor, since on a card more is made in that time.
const LEAST: Duration = Duration::from_millis(1200);
/// As with the other engines: of a longer wait so much goes to speaking.
const SPEAKING: f64 = 0.85;
/// The helper is asked so many times for the same before the voices are given up.
const TRIES: u32 = 2;
/// A sentence in which words seem to be left out is said again so many times, each time in another way. The
/// one with the fewest left out is taken.
const TAKES: u32 = 3;
/// How long to wait for another set of ours to have ended its run, when both want the card's memory.
const OTHERS_END: Duration = Duration::from_secs(20);

pub struct OnCard {
    set: Set,
    voices: Vec<speech::Voice>,
    in_words: InWords,
    own: Arc<OwnWords>,
    shared: Arc<Shared>,
}

/// What the threads have as well.
struct Shared {
    set: Set,
    speaker: Speaker,
    drivers: Option<PathBuf>,
    voices: PathBuf,
    news: OnNews,
    times: WordTimes,
    runs: Mutex<VecDeque<Listed>>,
    /// Somebody has taken a sentence, or a run is over.
    changed: Condvar,
    /// Held by whoever has the helper work: one run at a time, or getting ready.
    making: Mutex<()>,
    pace: Mutex<Pace>,
    /// How many times in a row it went wrong.
    failures: Mutex<u32>,
    last_made: Mutex<Instant>,
    neighbours: Neighbours,
    /// Goes with the last who has this, which ends the thread that looks after the time.
    _here: Sender<()>,
}

struct Listed {
    run: Arc<Run>,
    /// How many are in the middle of one of its sentences.
    takers: usize,
    /// The sentence after the last that was taken.
    next: usize,
}

/// The sets that share a card: those that are open. Where there is no room for two, one has the other leave.
#[derive(Clone, Default)]
pub struct Neighbours(Arc<Mutex<Vec<Weak<Shared>>>>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl OnCard {
    /// Nothing is put on the card yet: that is done for the first sentence, or by
    /// [`SpeechEngine::get_ready`].
    pub fn new(
        set: Set,
        program: Program,
        own: Arc<OwnWords>,
        news: OnNews,
        neighbours: &Neighbours,
        rest_after: Duration,
    ) -> Result<Self, SpeechError> {
        let in_words = InWords::new(Fallbacks::guessing()?)?;
        let (here, gone) = channel();
        let (drivers, voices) = (program.driver_cache.clone(), program.voices.clone());
        let shared = Arc::new(Shared {
            speaker: Speaker::new(program, Patience::default(), |_| {}),
            set: set.clone(),
            drivers,
            voices,
            news,
            times: WordTimes::new(),
            runs: Mutex::default(),
            changed: Condvar::new(),
            making: Mutex::default(),
            pace: Mutex::default(),
            failures: Mutex::default(),
            last_made: Mutex::new(Instant::now()),
            neighbours: neighbours.clone(),
            _here: here,
        });
        let resting = Arc::downgrade(&shared);
        // Without the thread the helper stays until another set is chosen.
        let _ = std::thread::Builder::new().name("voices at rest".to_string()).spawn(move || {
            let mut left = rest_after;
            while gone.recv_timeout(left) == Err(RecvTimeoutError::Timeout) {
                let Some(shared) = resting.upgrade() else { return };
                left = shared.rest(rest_after);
            }
        });
        let mut open = lock(&neighbours.0);
        open.retain(|other| other.strong_count() > 0);
        open.push(Arc::downgrade(&shared));
        let voices = set.voices.iter().map(|one| one.voice.clone()).collect();
        Ok(Self { set, voices, in_words, own, shared })
    }

    /// Whether the voices are on the card now.
    pub fn is_on_the_card(&self) -> bool {
        self.shared.speaker.is_open()
    }

    /// The last things that were said in one go. For measuring how good the cuts are.
    pub fn said_in_one_go(&self) -> Vec<InOneGo> {
        lock(&self.shared.runs).iter().map(|listed| listed.run.as_cut()).collect()
    }

    fn voice(&self, id: &str) -> Result<&OneVoice, SpeechError> {
        let known = self.set.voices.iter().find(|one| one.voice.id == id);
        known.ok_or_else(|| SpeechError::UnknownVoice(id.to_string()))
    }

    fn sentence(&self, text: &str, voice: &OneVoice) -> Result<Sentence, SpeechError> {
        let written = self.in_words.write(text, voice.voice.accent, &self.own.list())?;
        Ok(Sentence::new(text, self.own.manner(text), written))
    }

    fn take<'a>(
        &'a self,
        sentence: Sentence,
        next: &[&str],
        voice: &'a OneVoice,
        speed: Speed,
    ) -> Taking<'a> {
        let finish = Finish::new(SAMPLE_RATE, speed, voice.gain, sentence.words.clone());
        let next = next.iter().filter(|next| has_words(next)).map(ToString::to_string).collect();
        Taking {
            engine: self,
            sentence,
            next,
            voice,
            speed,
            finish,
            joined: None,
            tries: 0,
            take: 0,
            best: None,
            over: false,
        }
    }
}

impl Drop for OnCard {
    fn drop(&mut self) {
        // The helper ends when its last run has been left off.
        lock(&self.shared.runs).iter().for_each(|listed| listed.run.stop.ask());
    }
}

impl SpeechEngine for OnCard {
    fn id(&self) -> &str {
        &self.set.id
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn voices(&self) -> &[speech::Voice] {
        &self.voices
    }

    fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        speak_unless_stopped(self, text, voice, speed, &Stop::default())
    }

    fn begin<'a>(
        &'a self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        self.begin_among(text, &[], voice, speed)
    }

    fn begin_among<'a>(
        &'a self,
        text: &str,
        next: &[&str],
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        let voice = self.voice(voice)?;
        Ok(Box::new(self.take(self.sentence(text, voice)?, next, voice, speed)))
    }

    fn get_ready(&self, voice: &str, stop: &Stop) -> Result<(), SpeechError> {
        let _making = lock(&self.shared.making);
        Ok(self.shared.get_ready(&self.voice(voice)?.voice.id, stop)?)
    }

    fn is_at_rest(&self) -> bool {
        lock(&self.shared.runs).iter().all(|listed| listed.run.is_over())
    }

    fn pace(&self) -> Option<Pace> {
        Some(*lock(&self.shared.pace))
    }

    fn manner(&self, text: &str) -> String {
        self.own.manner(text)
    }

    /// It knows one pace, and what is heard at twice that is half of what was made.
    fn work_at(&self, speed: Speed) -> f64 {
        speed.factor()
    }

    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        let sentence = Sentence::new(said, String::new(), spelled(said));
        let mut taking = self.take(sentence, &[], self.voice(voice)?, Speed::NORMAL);
        let piece = taking.next(Duration::MAX, &Stop::default())?;
        Ok(piece.map_or_else(|| Utterance::nothing(SAMPLE_RATE), |piece| piece.utterance))
    }
}

fn has_words(text: &str) -> bool {
    text.contains(char::is_alphanumeric)
}

impl Shared {
    /// The run that has this sentence, if one has it or will have it; and which of its sentences it is.
    fn find(
        &self,
        runs: &mut VecDeque<Listed>,
        sentence: &Sentence,
        voice: &str,
    ) -> Option<(Arc<Run>, usize)> {
        let is_it = |one: &Sentence| one.text == sentence.text && one.manner == sentence.manner;
        for listed in runs.iter_mut().rev().filter(|listed| listed.run.voice == voice) {
            let run = &listed.run;
            // The same words can be there twice. The next ones are the likeliest.
            let count = run.sentences.len();
            let at = (listed.next..count).chain(0..listed.next).find(|at| is_it(&run.sentences[*at]));
            if let Some(at) = at.filter(|at| run.can_give(*at, &self.times)) {
                listed.takers += 1;
                listed.next = at + 1;
                return Some((run.clone(), at));
            }
        }
        None
    }

    /// Nobody is in the middle of a sentence of this run any more, or one less. `wants_no_more`: whoever it
    /// was will not come for the rest.
    fn leave(&self, run: &Arc<Run>, wants_no_more: bool) {
        let mut runs = lock(&self.runs);
        if let Some(listed) = runs.iter_mut().find(|listed| Arc::ptr_eq(&listed.run, run)) {
            listed.takers -= 1;
            if wants_no_more && listed.takers == 0 {
                run.stop.ask();
            }
        }
        drop(runs);
        self.changed.notify_all();
    }

    /// Begins a run in place of whatever is still being made, as soon as nobody is in the middle of a
    /// sentence of that. Another may have begun one with the same sentence meanwhile.
    fn begin(
        self: &Arc<Self>,
        run: Run,
        may_find: bool,
        stop: &Stop,
    ) -> Result<(Arc<Run>, usize), SpeechError> {
        let mut runs = lock(&self.runs);
        loop {
            if stop.is_asked() {
                return Err(SpeechError::Stopped);
            }
            if may_find && let Some(found) = self.find(&mut runs, &run.sentences[0], &run.voice) {
                return Ok(found);
            }
            if runs.iter().all(|listed| listed.takers == 0 || listed.run.is_over()) {
                break;
            }
            // Not for ever: it may be asked to stop just before it waits.
            let soon = Duration::from_millis(20);
            runs = match self.changed.wait_timeout(runs, soon) {
                Ok((runs, _)) => runs,
                Err(poisoned) => poisoned.into_inner().0,
            };
        }
        runs.iter().filter(|listed| !listed.run.is_over()).for_each(|listed| listed.run.stop.ask());
        while runs.len() >= RUNS {
            runs.pop_front();
        }
        let run = Arc::new(run);
        runs.push_back(Listed { run: run.clone(), takers: 1, next: 1 });
        drop(runs);
        let (shared, making) = (self.clone(), run.clone());
        let begun = std::thread::Builder::new().name("voices".to_string()).spawn(move || {
            let how = catch_unwind(AssertUnwindSafe(|| {
                let _making = lock(&shared.making);
                shared.make(&making)
            }));
            // However it ended, nobody is to wait for more of it.
            making.end(how.unwrap_or_else(|_| Err(Broken::Failed("it was given up".to_string()))));
            shared.changed.notify_all();
        });
        if let Err(error) = begun {
            run.end(Err(Broken::Failed(error.to_string())));
        }
        Ok((run, 0))
    }

    /// Has the helper say all of it.
    fn make(&self, run: &Run) -> Result<(), Broken> {
        if run.stop.is_asked() {
            return Err(Broken::LeftOff);
        }
        self.get_ready(&run.voice, &run.stop)?;
        let text = run.text();
        run.begins();
        let begun = Instant::now();
        let said = (|| {
            let mut reading = if run.sentences.len() > 1 {
                self.speaker.speak_in_one(&text, &run.voice, run.take)?
            } else {
                self.speaker.speak_take(&text, &run.voice, run.take)?
            };
            while let Some(part) = reading.next_part(&run.stop)? {
                run.add(&part.samples);
            }
            Ok(())
        })();
        *lock(&self.last_made) = Instant::now();
        let made_ms = run.samples() as u64 * 1000 / u64::from(SAMPLE_RATE);
        if made_ms > 0 {
            let took_ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
            lock(&self.pace).note(made_ms, took_ms);
        }
        match said {
            Ok(()) => {
                *lock(&self.failures) = 0;
                Ok(())
            }
            Err(VoicesError::Stopped) => Err(Broken::LeftOff),
            Err(error) => {
                let failures = {
                    let mut failures = lock(&self.failures);
                    *failures += 1;
                    *failures
                };
                if failures < TRIES {
                    return Err(Broken::Failed(error.to_string()));
                }
                // The next time somebody asks for it, it is tried anew.
                *lock(&self.failures) = 0;
                self.speaker.close();
                Err(self.unavailable(&error))
            }
        }
    }

    /// Has the voices on the card, and this one ready. To be called by whoever has [`Shared::making`].
    fn get_ready(&self, voice: &str, stop: &Stop) -> Result<(), Broken> {
        if self.speaker.is_ready(&self.set.file, voice) {
            return Ok(());
        }
        if self.speaker.is_open() {
            // Another voice of the same file is a moment's work.
            return self.speaker.prepare(voice, stop).map_err(|error| self.broken(&error));
        }
        let mark = self.drivers.as_ref().map(|drivers| drivers.join(format!("{}.once", self.set.file)));
        (self.news)(News::GettingReady { first: mark.as_ref().is_some_and(|mark| !mark.exists()) });
        let mut opened = self.open(voice, stop);
        if let Err(Broken::Failed(_)) = opened {
            opened = self.open(voice, stop);
        }
        *lock(&self.last_made) = Instant::now();
        match opened {
            Ok(card) => {
                // The driver has translated the work of these voices for its card, which it does once. If that
                // cannot be noted, the next start says once more that it takes longer.
                if let Some(mark) = mark.filter(|mark| !mark.exists()) {
                    let _ = mark.parent().map(std::fs::create_dir_all);
                    let _ = std::fs::write(mark, card.name);
                }
                (self.news)(News::Ready);
                Ok(())
            }
            Err(Broken::Failed(reason)) => Err(self.told(Lacks::Program, reason)),
            Err(broken) => {
                if !matches!(broken, Broken::Unavailable { .. }) {
                    (self.news)(News::Ready);
                }
                Err(broken)
            }
        }
    }

    fn open(&self, voice: &str, stop: &Stop) -> Result<Card, Broken> {
        let mut card = self.card()?;
        if !self.has_room(&card) {
            self.have_others_leave(stop);
            card = self.card()?;
        }
        if !self.has_room(&card) {
            let (free, wanted) = (card.free_mb.unwrap_or_default(), self.set.memory_mb);
            let reason = format!("{} has {free} MB free, and {wanted} are needed", card.name);
            return Err(self.told(Lacks::CardMemory, reason));
        }
        let file =
            VoiceFile { engine: self.set.engine, file: self.set.file.clone(), card: Some(card.number) };
        let voices = self.set.voices.iter();
        let voices = voices.map(|one| Voice { id: one.voice.id.clone(), from: one.from.clone() }).collect();
        self.speaker.open(file, voices, voice, stop).map_err(|error| self.broken(&error))?;
        Ok(card)
    }

    /// The card that does the work.
    fn card(&self) -> Result<Card, Broken> {
        let found = self.speaker.cards().map_err(|error| match error {
            VoicesError::Failed { reason, .. } => self.told(Lacks::Program, reason),
            error => self.broken(&error),
        })?;
        let Some(card) = cards::pick(&found) else {
            return Err(self.told(Lacks::Card, "there is no card that it can work on".to_string()));
        };
        match card.memory_mb {
            Some(has) if has < self.set.memory_mb => {
                let reason = format!("{} has {has} MB, and {} are needed", card.name, self.set.memory_mb);
                Err(self.told(Lacks::Card, reason))
            }
            _ => Ok(card.clone()),
        }
    }

    /// Only a card with memory of its own says how much of it is free.
    fn has_room(&self, card: &Card) -> bool {
        card.kind != CardKind::Separate || card.free_mb.is_none_or(|free| free >= self.set.memory_mb)
    }

    /// Has other sets of ours give the card's memory back, when what they are at is done.
    fn have_others_leave(&self, stop: &Stop) {
        let others: Vec<Arc<Shared>> = lock(&self.neighbours.0).iter().filter_map(Weak::upgrade).collect();
        let begun = Instant::now();
        for other in others.iter().filter(|other| !std::ptr::eq(&***other, self)) {
            while other.speaker_is_busy() && begun.elapsed() < OTHERS_END && !stop.is_asked() {
                std::thread::sleep(Duration::from_millis(50));
            }
            if !other.speaker_is_busy() {
                other.speaker.close();
            }
        }
    }

    fn speaker_is_busy(&self) -> bool {
        lock(&self.runs).iter().any(|listed| !listed.run.is_over())
    }

    fn broken(&self, error: &VoicesError) -> Broken {
        match error {
            VoicesError::Stopped => Broken::LeftOff,
            VoicesError::Failed { failure: Failure::FileMissing | Failure::FileWrong, reason } => {
                Broken::VoiceFile { path: self.voices.join(&self.set.file), reason: reason.clone() }
            }
            VoicesError::Failed { failure: Failure::Engine | Failure::NoEngine, .. } => {
                self.unavailable(error)
            }
            error => Broken::Failed(error.to_string()),
        }
    }

    /// It is given up. Whether that is for want of memory the card can tell, and else nobody.
    fn unavailable(&self, error: &VoicesError) -> Broken {
        let is_full = matches!(error, VoicesError::Failed { failure: Failure::Engine, .. })
            && self
                .speaker
                .cards()
                .is_ok_and(|found| cards::pick(&found).is_some_and(|card| !self.has_room(card)));
        self.told(if is_full { Lacks::CardMemory } else { Lacks::Program }, error.to_string())
    }

    fn told(&self, lacks: Lacks, reason: String) -> Broken {
        (self.news)(News::Unavailable { lacks, reason: reason.clone() });
        Broken::Unavailable { lacks, reason }
    }

    /// Has the helper end if nothing was made for so long, and says when to look again.
    fn rest(&self, rest_after: Duration) -> Duration {
        let Ok(_making) = self.making.try_lock() else { return rest_after };
        let left = rest_after.saturating_sub(lock(&self.last_made).elapsed());
        if left.is_zero() {
            self.speaker.close();
            return rest_after;
        }
        left
    }
}

/// A sentence that is being taken out of a run.
struct Taking<'a> {
    engine: &'a OnCard,
    sentence: Sentence,
    /// What comes after it in its paragraph.
    next: Vec<String>,
    voice: &'a OneVoice,
    speed: Speed,
    finish: Finish,
    joined: Option<(Arc<Run>, usize)>,
    tries: u32,
    /// In which way it is being said.
    take: u32,
    /// How it was said before, with how many words left out.
    best: Option<AsSaid>,
    over: bool,
}

/// A sentence that has been said.
struct AsSaid {
    sound: Vec<f32>,
    said: Vec<Said>,
    left_out: usize,
}

impl Speaking for Taking<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if self.over {
            return Ok(None);
        }
        if !has_words(&self.sentence.written) {
            self.over = true;
            return Ok(Some(Piece { utterance: Utterance::nothing(SAMPLE_RATE), rest_ms: None }));
        }
        let shared = self.engine.shared.clone();
        let begun = Instant::now();
        loop {
            let (run, at) = self.join(stop)?;
            if stop.is_asked() {
                self.leave(true);
                return Err(SpeechError::Stopped);
            }
            let made = run.samples();
            match run.look(at, &shared.times) {
                Look::Whole(sound) => {
                    self.leave(false);
                    if let Some(AsSaid { sound, said, .. }) = self.judge(sound) {
                        self.over = true;
                        return Ok(Some(self.finish.end(&sound, &said)));
                    }
                    continue;
                }
                Look::Part { sound, said } => {
                    if self.is_time(patience, begun, &run, &said)
                        && let Some(piece) = self.finish.so_far(&sound, &said)
                    {
                        return Ok(Some(piece));
                    }
                }
                Look::NoMore => {}
                Look::Broken(broken) => {
                    self.leave(false);
                    // It was only asked for once more.
                    if let Some(AsSaid { sound, said, .. }) = self.best.take() {
                        self.over = true;
                        return Ok(Some(self.finish.end(&sound, &said)));
                    }
                    let goes_on = matches!(broken, Broken::Failed(_) | Broken::LeftOff);
                    // Half of a sentence cannot be gone on with: another run would say it in another way.
                    if !goes_on || self.finish.given() > 0 || self.tries >= TRIES {
                        self.over = true;
                        return Err(match broken {
                            Broken::LeftOff => SpeechError::Model("it was left off".to_string()),
                            broken => broken.into(),
                        });
                    }
                    self.tries += u32::from(broken != Broken::LeftOff);
                    continue;
                }
            }
            run.wait(made, LOOK_AGAIN, stop);
        }
    }
}

impl Taking<'_> {
    /// The run that this sentence is in, begun if there is none.
    fn join(&mut self, stop: &Stop) -> Result<(Arc<Run>, usize), SpeechError> {
        if let Some(joined) = &self.joined {
            return Ok(joined.clone());
        }
        let (shared, voice) = (&self.engine.shared, self.voice.voice.id.as_str());
        let is_new = self.take > 0;
        let found = if is_new { None } else { shared.find(&mut lock(&shared.runs), &self.sentence, voice) };
        let joined = match found {
            Some(found) => found,
            None => shared.begin(Run::new(voice, self.take, self.together()?), !is_new, stop)?,
        };
        self.joined = Some(joined.clone());
        Ok(joined)
    }

    /// Takes a sentence that has been said to its end, or nothing where it is to be said once more: some of its
    /// words were left out, and nobody has heard any of it.
    fn judge(&mut self, sound: Vec<f32>) -> Option<AsSaid> {
        let sounds: Vec<&str> = self.sentence.sounds.iter().map(String::as_str).collect();
        let said = self.engine.shared.times.of(&sound, SAMPLE_RATE, &sounds);
        let now = AsSaid { left_out: left_out(&said, &sounds), sound, said };
        let best = match self.best.take() {
            Some(before) if before.left_out <= now.left_out => before,
            _ => now,
        };
        if best.left_out == 0 || self.finish.given() > 0 || self.take + 1 >= TAKES {
            return Some(best);
        }
        self.best = Some(best);
        self.take += 1;
        None
    }

    /// This sentence and as many after it as are said in one go.
    fn together(&self) -> Result<Vec<Sentence>, SpeechError> {
        let mut together = vec![self.sentence.clone()];
        let mut letters = self.sentence.written.chars().count();
        for next in &self.next {
            let next = self.engine.sentence(next, self.voice)?;
            letters += 1 + next.written.chars().count();
            if !feeding::go_together(self.engine.set.engine, letters) {
                break;
            }
            // One in which nothing is said would have no place in the sound.
            if has_words(&next.written) && !next.sounds.is_empty() {
                together.push(next);
            }
        }
        Ok(together)
    }

    /// Whether the words that have been said are to be handed over now.
    fn is_time(&self, patience: Duration, begun: Instant, run: &Run, said: &[Said]) -> bool {
        if patience == Duration::MAX {
            return false;
        }
        if patience > HURRY {
            return begun.elapsed() >= patience.mul_f64(SPEAKING);
        }
        // Somebody hears nothing. The sentence can begin when it will not stop again before its end: at once,
        // where more is made in a second than is heard in one.
        let speed = self.speed.factor();
        let heard = |ms: u32| f64::from(ms) / 1000.0 / speed;
        let given = self.finish.given();
        let ready =
            heard(said.last().map_or(0, |word| word.end_ms)) - given as f64 / f64::from(SAMPLE_RATE) / speed;
        let head_start = heard(estimated_ms(&self.sentence.text)) * (1.0 - run.quickness() / speed);
        ready >= LEAST.as_secs_f64().max(if given == 0 { head_start } else { 0.0 })
    }

    fn leave(&mut self, wants_no_more: bool) {
        if let Some((run, _)) = self.joined.take() {
            self.engine.shared.leave(&run, wants_no_more);
        }
    }
}

impl Drop for Taking<'_> {
    fn drop(&mut self) {
        self.leave(true);
    }
}
