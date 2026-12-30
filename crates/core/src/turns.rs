//! Who speaks first, where one engine serves what somebody is listening to and what can wait,
//! such as a book that is being written to files.
//!
//! [`First`] and [`Patient`] are the same engine with other manners. A patient sentence is begun
//! only when nothing is wanted by those who come first, and when one of them hears nothing until
//! the next sentence is there ([`Turns::awaited`]), a patient sentence that has been begun is
//! given up and spoken again later: a long one can take a slow computer several seconds.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::pace::Pace;
use crate::speech::{
    Piece, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice, speak_among_unless_stopped,
    speak_unless_stopped,
};

/// Whoever comes first asks for one sentence right after the other until there are enough. In
/// between nothing is wanted for a moment, which is no time to begin a long sentence.
const NOTHING_FOR: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Turns {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    /// Sentences that come first and are not done.
    first: usize,
    /// When the last of them was done, or somebody has asked for one.
    last_done: Option<Instant>,
    /// Somebody hears nothing until the next sentence is there.
    awaited: bool,
    /// Ends the patient sentence that is being spoken.
    patient: Option<Arc<Stop>>,
    /// By the engine's id: one takes longer over the same sentence than another.
    paces: HashMap<String, Pace>,
}

impl Turns {
    /// Whether somebody hears nothing now, and waits for a sentence. Nothing patient is spoken
    /// meanwhile.
    pub fn awaited(&self, awaited: bool) {
        let patient = {
            let mut state = self.state();
            state.awaited = awaited;
            if awaited { state.patient.clone() } else { None }
        };
        match patient {
            Some(sentence) => sentence.ask(),
            None => self.changed.notify_all(),
        }
    }

    /// Somebody has asked to hear something, and it will be wanted in a moment: a patient sentence
    /// is given up. Before whoever plays it can say so with [`awaited`](Self::awaited), it may have
    /// to wait for a sentence of its own that stands behind the patient one.
    pub fn give_way(&self) {
        let patient = {
            let mut state = self.state();
            state.last_done = Some(Instant::now());
            state.patient.clone()
        };
        if let Some(sentence) = patient {
            sentence.ask();
        }
    }

    /// How fast this computer speaks with the engine of this id, by all that was spoken in turns.
    pub fn pace(&self, engine: &str) -> Pace {
        self.state().paces.get(engine).copied().unwrap_or_default()
    }

    /// So much speech at normal speed was made by the engine of this id in so much time.
    pub fn note(&self, engine: &str, made_ms: u64, took_ms: u64) {
        self.state().paces.entry(engine.to_string()).or_default().note(made_ms, took_ms);
    }

    /// The pace is that of normal speed, whatever `speed` somebody listens at. An engine that knows its pace
    /// itself is taken at its word.
    fn note_said(&self, engine: &dyn SpeechEngine, utterance: &Utterance, begun: Instant, speed: Speed) {
        if let Some(pace) = engine.pace() {
            self.state().paces.insert(engine.id().to_string(), pace);
            return;
        }
        let took_ms = begun.elapsed().div_f64(engine.work_at(speed).max(f64::MIN_POSITIVE)).as_millis();
        self.note(engine.id(), utterance.duration_ms().into(), u64::try_from(took_ms).unwrap_or(u64::MAX));
    }

    /// Waits until a patient sentence may be spoken, and returns what ends it. The engine may still be at
    /// sentences that somebody will want who comes first.
    fn wait_for_turn(&self, engine: &dyn SpeechEngine, stop: &Stop) -> Result<Arc<Stop>, SpeechError> {
        let mut state = self.state();
        loop {
            if stop.is_asked() {
                return Err(SpeechError::Stopped);
            }
            let since = state.last_done.map_or(NOTHING_FOR, |done| done.elapsed());
            if state.first > 0 || state.awaited || state.patient.is_some() {
                state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
            } else if since < NOTHING_FOR || !engine.is_at_rest() {
                let look_again = NOTHING_FOR.checked_sub(since).unwrap_or(NOTHING_FOR);
                state = match self.changed.wait_timeout(state, look_again) {
                    Ok((state, _)) => state,
                    Err(poisoned) => poisoned.into_inner().0,
                };
            } else {
                let sentence = Arc::<Stop>::default();
                state.patient = Some(sentence.clone());
                return Ok(sentence);
            }
        }
    }

    /// Has whoever waits look again. Not between their last look and their waiting, when they
    /// would not notice: they hold the lock then.
    fn wake(&self) {
        drop(self.state());
        self.changed.notify_all();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A sentence that comes first, for as long as this lives.
struct Ahead<'a>(&'a Turns);

impl<'a> Ahead<'a> {
    fn of(turns: &'a Turns) -> Self {
        turns.state().first += 1;
        Self(turns)
    }
}

impl Drop for Ahead<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.first -= 1;
        state.last_done = Some(Instant::now());
        drop(state);
        self.0.changed.notify_all();
    }
}

/// A patient sentence that is being spoken, for as long as this lives. There is one at a time.
struct Begun<'a>(&'a Turns);

impl Drop for Begun<'_> {
    fn drop(&mut self) {
        self.0.state().patient = None;
        self.0.changed.notify_all();
    }
}

/// The engine for what somebody listens to.
pub struct First {
    engine: Arc<dyn SpeechEngine>,
    turns: Arc<Turns>,
}

impl First {
    pub fn new(engine: Arc<dyn SpeechEngine>, turns: Arc<Turns>) -> Self {
        Self { engine, turns }
    }
}

impl SpeechEngine for First {
    fn id(&self) -> &str {
        self.engine.id()
    }

    fn sample_rate(&self) -> u32 {
        self.engine.sample_rate()
    }

    fn voices(&self) -> &[Voice] {
        self.engine.voices()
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
        // From here to the end of the sentence nothing patient comes in between.
        let ahead = Ahead::of(&self.turns);
        let speaking = self.engine.begin_among(text, next, voice, speed)?;
        Ok(Box::new(Aloud { engine: &*self.engine, speaking, speed, ahead }))
    }

    fn get_ready(&self, voice: &str, stop: &Stop) -> Result<(), SpeechError> {
        self.engine.get_ready(voice, stop)
    }

    fn is_at_rest(&self) -> bool {
        self.engine.is_at_rest()
    }

    fn pace(&self) -> Option<Pace> {
        self.engine.pace()
    }

    fn work_at(&self, speed: Speed) -> f64 {
        self.engine.work_at(speed)
    }

    fn manner(&self, text: &str) -> String {
        self.engine.manner(text)
    }

    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        let _ahead = Ahead::of(&self.turns);
        self.engine.speak_spelled(said, voice)
    }
}

/// A sentence that comes first, piece by piece.
struct Aloud<'a> {
    engine: &'a dyn SpeechEngine,
    speaking: Box<dyn Speaking + 'a>,
    speed: Speed,
    ahead: Ahead<'a>,
}

impl Speaking for Aloud<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        let turns = self.ahead.0;
        // With a patient sentence before it, how long it takes says nothing about the computer.
        let alone = turns.state().patient.is_none();
        let begun = Instant::now();
        let piece = self.speaking.next(patience, stop)?;
        if let Some(piece) = piece.as_ref().filter(|_| alone) {
            turns.note_said(self.engine, &piece.utterance, begun, self.speed);
        }
        Ok(piece)
    }
}

/// The engine for what can wait.
pub struct Patient {
    engine: Arc<dyn SpeechEngine>,
    turns: Arc<Turns>,
}

impl Patient {
    pub fn new(engine: Arc<dyn SpeechEngine>, turns: Arc<Turns>) -> Self {
        Self { engine, turns }
    }
}

impl SpeechEngine for Patient {
    fn id(&self) -> &str {
        self.engine.id()
    }

    fn sample_rate(&self) -> u32 {
        self.engine.sample_rate()
    }

    fn voices(&self) -> &[Voice] {
        self.engine.voices()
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
        let (text, voice) = (text.to_string(), voice.to_string());
        let next = next.iter().map(ToString::to_string).collect();
        Ok(Box::new(InTurn { patient: self, text, next, voice, speed, said: false }))
    }

    fn get_ready(&self, voice: &str, stop: &Stop) -> Result<(), SpeechError> {
        self.engine.get_ready(voice, stop)
    }

    fn is_at_rest(&self) -> bool {
        self.engine.is_at_rest()
    }

    fn pace(&self) -> Option<Pace> {
        self.engine.pace()
    }

    fn manner(&self, text: &str) -> String {
        self.engine.manner(text)
    }

    fn work_at(&self, speed: Speed) -> f64 {
        self.engine.work_at(speed)
    }

    /// At once: somebody has pressed a button for it.
    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        self.engine.speak_spelled(said, voice)
    }
}

/// A sentence that waits for its turn. It comes in one piece: nobody waits to hear it.
struct InTurn<'a> {
    patient: &'a Patient,
    text: String,
    next: Vec<String>,
    voice: String,
    speed: Speed,
    said: bool,
}

impl Speaking for InTurn<'_> {
    fn next(&mut self, _patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if std::mem::replace(&mut self.said, true) {
            return Ok(None);
        }
        let Patient { engine, turns } = self.patient;
        loop {
            // Whoever stops it may do so while it waits.
            let waking = turns.clone();
            let turn = stop.during(move || waking.wake(), || turns.wait_for_turn(&**engine, stop));
            let sentence = turn.ok_or(SpeechError::Stopped)??;
            let _begun = Begun(turns);
            let begun = Instant::now();
            let end = sentence.clone();
            let next: Vec<&str> = self.next.iter().map(String::as_str).collect();
            let (text, voice) = (&self.text, &self.voice);
            let speak = || speak_among_unless_stopped(&**engine, text, &next, voice, self.speed, &sentence);
            match stop.during(move || end.ask(), speak).ok_or(SpeechError::Stopped)? {
                // It has given way, and is spoken from its beginning when its turn has come again.
                Err(SpeechError::Stopped) if !stop.is_asked() => {}
                Ok(utterance) => {
                    turns.note_said(&**engine, &utterance, begun, self.speed);
                    return Ok(Some(Piece { utterance, rest_ms: None }));
                }
                Err(error) => return Err(error),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Speaks for as long as it is let: every sentence waits for a word from the test.
    #[derive(Default)]
    struct Slow {
        state: Mutex<Spoken>,
        changed: Condvar,
    }

    #[derive(Default)]
    struct Spoken {
        /// What was begun, in its order.
        begun: Vec<String>,
        given_up: Vec<String>,
        /// How many sentences may end.
        let_go: usize,
    }

    const PATIENCE: Duration = Duration::from_secs(20);

    impl Slow {
        fn let_go(&self) {
            self.state.lock().unwrap().let_go += 1;
            self.changed.notify_all();
        }

        fn until(&self, there: impl Fn(&Spoken) -> bool) {
            let state = self.state.lock().unwrap();
            let (_state, late) =
                self.changed.wait_timeout_while(state, PATIENCE, |state| !there(state)).unwrap();
            assert!(!late.timed_out(), "it never came");
        }

        fn begun(&self) -> Vec<String> {
            self.state.lock().unwrap().begun.clone()
        }

        fn given_up(&self) -> Vec<String> {
            self.state.lock().unwrap().given_up.clone()
        }
    }

    impl SpeechEngine for Arc<Slow> {
        fn id(&self) -> &str {
            "slow"
        }
        fn sample_rate(&self) -> u32 {
            1000
        }
        fn voices(&self) -> &[Voice] {
            &[]
        }
        fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
            speak_unless_stopped(self, text, voice, speed, &Stop::default())
        }
        /// As one that makes all of it at normal speed, a hundred times as much here.
        fn work_at(&self, speed: Speed) -> f64 {
            if speed == Speed::NORMAL { 1.0 } else { 100.0 }
        }
        fn begin<'a>(
            &'a self,
            text: &str,
            _voice: &str,
            _speed: Speed,
        ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
            Ok(Box::new(Slowly { slow: self.clone(), text: text.to_string(), said: false }))
        }
    }

    struct Slowly {
        slow: Arc<Slow>,
        text: String,
        said: bool,
    }

    impl Speaking for Slowly {
        fn next(&mut self, _patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
            if std::mem::replace(&mut self.said, true) {
                return Ok(None);
            }
            let text = &self.text;
            let slow = &self.slow;
            let waking = slow.clone();
            let end = move || {
                drop(waking.state.lock().unwrap());
                waking.changed.notify_all();
            };
            let work = || {
                let mut state = slow.state.lock().unwrap();
                state.begun.push(text.to_string());
                slow.changed.notify_all();
                state = slow.changed.wait_while(state, |now| now.let_go == 0 && !stop.is_asked()).unwrap();
                if stop.is_asked() {
                    state.given_up.push(text.to_string());
                    slow.changed.notify_all();
                    return Err(SpeechError::Stopped);
                }
                state.let_go -= 1;
                Ok(())
            };
            stop.during(end, work).ok_or(SpeechError::Stopped)??;
            let samples = vec![0.0; 10_000];
            let utterance = Utterance { samples, sample_rate: 1000, words: Vec::new(), skipped: Vec::new() };
            Ok(Some(Piece { utterance, rest_ms: None }))
        }
    }

    struct Stage {
        engine: Arc<Slow>,
        turns: Arc<Turns>,
        first: Arc<First>,
        patient: Arc<Patient>,
    }

    fn stage() -> Stage {
        let engine = Arc::new(Slow::default());
        let turns = Arc::new(Turns::default());
        let first = Arc::new(First::new(Arc::new(engine.clone()), turns.clone()));
        let patient = Arc::new(Patient::new(Arc::new(engine.clone()), turns.clone()));
        Stage { engine, turns, first, patient }
    }

    type Saying = std::thread::JoinHandle<Result<Utterance, SpeechError>>;

    fn speak(engine: Arc<impl SpeechEngine + 'static>, text: &'static str, stop: &Arc<Stop>) -> Saying {
        let stop = stop.clone();
        std::thread::spawn(move || speak_unless_stopped(&*engine, text, "v", Speed::NORMAL, &stop))
    }

    #[test]
    fn what_can_wait_is_spoken_when_nothing_else_is_wanted() {
        let Stage { engine, patient, turns, .. } = stage();
        let speaking = speak(patient, "patient", &Arc::default());
        engine.let_go();
        assert_eq!(speaking.join().unwrap().unwrap().duration_ms(), 10_000);
        assert!(turns.pace("slow").time_for(1000).is_some(), "it was noted how long that took");
        assert_eq!(turns.pace("another").time_for(1000), None, "which says nothing of another engine");
    }

    #[test]
    fn the_pace_is_that_of_normal_speed_whatever_somebody_listens_at() {
        for is_first in [true, false] {
            let Stage { engine, turns, first, patient } = stage();
            let engine_in_turn: Arc<dyn SpeechEngine> = if is_first { first } else { patient };
            let twice = Speed::try_from(2.0).unwrap();
            assert_eq!(engine_in_turn.work_at(twice), 100.0, "it is passed on");
            let speaking = std::thread::spawn(move || engine_in_turn.speak("fast", "v", twice).map(|_| ()));
            engine.until(|state| state.begun.len() == 1);
            std::thread::sleep(Duration::from_millis(500));
            engine.let_go();
            speaking.join().unwrap().unwrap();
            // Ten seconds of speech in half a second is 0.05, and at normal speed a hundredth of that.
            let share = turns.pace("slow").share().unwrap();
            assert!(share < 0.01, "{share}");
        }
    }

    #[test]
    fn it_is_not_begun_while_somebody_who_comes_first_has_a_sentence_spoken() {
        let Stage { engine, first, patient, .. } = stage();
        let one = speak(first.clone(), "first 1", &Arc::default());
        engine.until(|state| state.begun.len() == 1);
        let waiting = speak(patient, "patient", &Arc::default());
        std::thread::sleep(2 * NOTHING_FOR);
        assert_eq!(engine.begun(), ["first 1"]);
        engine.let_go();
        one.join().unwrap().unwrap();
        // The next one of theirs comes at once, and before it.
        let two = speak(first, "first 2", &Arc::default());
        engine.until(|state| state.begun.len() == 2);
        assert_eq!(engine.begun(), ["first 1", "first 2"]);
        engine.let_go();
        two.join().unwrap().unwrap();
        engine.let_go();
        waiting.join().unwrap().unwrap();
        assert_eq!(engine.begun(), ["first 1", "first 2", "patient"]);
    }

    #[test]
    fn it_is_given_up_when_somebody_hears_nothing_and_spoken_again_afterwards() {
        let Stage { engine, turns, first, patient } = stage();
        let waiting = speak(patient, "patient", &Arc::default());
        engine.until(|state| state.begun.len() == 1);
        turns.awaited(true);
        engine.until(|state| state.given_up.len() == 1);
        let heard = speak(first, "first", &Arc::default());
        engine.until(|state| state.begun.len() == 2);
        engine.let_go();
        heard.join().unwrap().unwrap();
        std::thread::sleep(2 * NOTHING_FOR);
        assert_eq!(engine.begun(), ["patient", "first"], "somebody still waits");
        turns.awaited(false);
        engine.let_go();
        waiting.join().unwrap().unwrap();
        assert_eq!(engine.begun(), ["patient", "first", "patient"]);
    }

    #[test]
    fn it_is_given_up_at_once_when_something_is_asked_for_and_begun_again_when_nothing_comes() {
        let Stage { engine, turns, patient, .. } = stage();
        let waiting = speak(patient, "patient", &Arc::default());
        engine.until(|state| state.begun.len() == 1);
        turns.give_way();
        engine.until(|state| state.given_up.len() == 1);
        engine.until(|state| state.begun.len() == 2);
        engine.let_go();
        waiting.join().unwrap().unwrap();
        turns.give_way();
    }

    #[test]
    fn a_sentence_that_is_only_made_ahead_does_not_end_it() {
        let Stage { engine, first, patient, .. } = stage();
        let waiting = speak(patient, "patient", &Arc::default());
        engine.until(|state| state.begun.len() == 1);
        let ahead = speak(first, "first", &Arc::default());
        engine.until(|state| state.begun.len() == 2);
        engine.let_go();
        engine.let_go();
        waiting.join().unwrap().unwrap();
        ahead.join().unwrap().unwrap();
        assert!(engine.given_up().is_empty());
    }

    #[test]
    fn of_two_that_can_wait_one_is_spoken_at_a_time_and_each_gives_way() {
        let Stage { engine, turns, patient, .. } = stage();
        let one = speak(patient.clone(), "patient", &Arc::default());
        engine.until(|state| state.begun.len() == 1);
        let two = speak(patient, "patient", &Arc::default());
        std::thread::sleep(2 * NOTHING_FOR);
        assert_eq!(engine.begun().len(), 1);
        turns.awaited(true);
        engine.until(|state| state.given_up.len() == 1);
        turns.awaited(false);
        engine.let_go();
        engine.let_go();
        for waiting in [one, two] {
            waiting.join().unwrap().unwrap();
        }
        assert_eq!(engine.begun().len(), 3);
    }

    #[test]
    fn whoever_asked_for_it_can_stop_it_while_it_waits_and_while_it_is_spoken() {
        let Stage { engine, turns, patient, .. } = stage();
        let stop = Arc::<Stop>::default();
        let speaking = speak(patient.clone(), "patient", &stop);
        engine.until(|state| state.begun.len() == 1);
        stop.ask();
        assert!(matches!(speaking.join().unwrap(), Err(SpeechError::Stopped)));

        turns.awaited(true);
        let stop = Arc::<Stop>::default();
        let waiting = speak(patient, "waiting", &stop);
        std::thread::sleep(Duration::from_millis(30));
        stop.ask();
        assert!(matches!(waiting.join().unwrap(), Err(SpeechError::Stopped)));
        assert_eq!(engine.begun(), ["patient"]);
    }
}
