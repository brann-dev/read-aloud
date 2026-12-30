//! Preparing sentences ahead of the listener.
//!
//! A [`Narration`] speaks the sentences of a text one after another on a thread of its
//! own and hands them over in order. It stays a certain time ahead and then waits, so a long
//! book does not fill the memory and a change of voice wastes little.
//!
//! A sentence is handed over in [pieces](Piece) where the listener would otherwise wait for it:
//! after Play and after a jump, when nothing is ready yet. How many it takes, the engine knows:
//! it is told how long the next one may take, which is less than the sound that is still to be
//! heard. On a quick computer nearly every sentence is one piece.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::speech::{Piece, SpeechEngine, SpeechError, Speed, Stop, rest_of_paragraph};

/// How long somebody may wait who has just pressed Play. A sentence that takes no longer than
/// this is made whole.
const FIRST_WAIT: Duration = Duration::from_millis(1500);

/// A sentence that is to be said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    pub text: String,
    /// The next one is in the same paragraph.
    pub goes_on: bool,
}

/// A piece of a sentence, or why there is none: the rest of the sentence is then left out, and
/// the next one follows.
#[derive(Debug)]
pub struct Prepared {
    /// Which sentence, counted from 0 in the list the narration was started with.
    pub sentence: usize,
    pub result: Result<Piece, SpeechError>,
}

impl Prepared {
    fn sound_ms(&self) -> u64 {
        self.result.as_ref().map_or(0, |piece| u64::from(piece.utterance.duration_ms()))
    }

    /// Whether nothing more comes of its sentence.
    fn ends_sentence(&self) -> bool {
        self.result.as_ref().map_or(true, |piece| piece.rest_ms.is_none())
    }
}

/// What [`Narration::next`] found.
#[derive(Debug)]
pub enum Next {
    Ready(Prepared),
    /// The next piece is still being spoken.
    NotYet,
    /// Everything has been handed over.
    Finished,
}

/// How far the narration is ahead of the listener before it waits: more than so many sentences,
/// and no less than so much sound.
#[derive(Debug, Clone, Copy)]
pub struct Ahead {
    pub sentences: usize,
    pub sound: Duration,
}

/// Dropping it ends it, and waits until its thread has ended too.
pub struct Narration {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    stop: Stop,
}

#[derive(Default)]
struct State {
    ready: VecDeque<Prepared>,
    /// How much of what was handed over has not been heard, as the listener said last.
    unheard_ms: u64,
    /// The last sentence that was begun.
    begun: Option<usize>,
    finished: bool,
}

impl Narration {
    /// Starts speaking `sentences` from number `first`, in `voice` and at `speed`, keeping
    /// `ahead` of the listener.
    pub fn start(
        engine: Arc<dyn SpeechEngine>,
        sentences: Arc<[Sentence]>,
        first: usize,
        voice: String,
        speed: Speed,
        ahead: Ahead,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let working = Working(shared.clone());
        let worker = std::thread::Builder::new()
            .name("narration".to_string())
            .spawn(move || {
                for sentence in first..sentences.len() {
                    if !working.0.wait_until_wanted(ahead) {
                        return;
                    }
                    working.0.state().begun = Some(sentence);
                    match working.0.say(&*engine, &sentences, sentence, &voice, speed) {
                        Ok(()) => {}
                        Err(SpeechError::Stopped) => return,
                        Err(error) => {
                            // It would be the same with every sentence after this one.
                            let is_over = matches!(error, SpeechError::Unavailable { .. });
                            working.0.put(Prepared { sentence, result: Err(error) });
                            if is_over {
                                return;
                            }
                        }
                    }
                }
            })
            .ok();
        Self { shared, worker }
    }

    /// The next piece, waiting up to `patience` for it.
    pub fn next(&self, patience: Duration) -> Next {
        let nothing = |state: &mut State| state.ready.is_empty() && !state.finished;
        let state = self.shared.state();
        let mut state = match self.shared.changed.wait_timeout_while(state, patience, nothing) {
            Ok((state, _)) => state,
            Err(poisoned) => poisoned.into_inner().0,
        };
        let Some(prepared) = state.ready.pop_front() else {
            return if state.finished { Next::Finished } else { Next::NotYet };
        };
        state.unheard_ms += prepared.sound_ms();
        drop(state);
        self.shared.changed.notify_all();
        Next::Ready(prepared)
    }

    /// Says how much of the sound that was handed over is still to be heard. It is what tells how
    /// much time there is for the next piece: a listener who never says it is taken to have
    /// heard nothing.
    pub fn note_unheard(&self, sound: Duration) {
        self.shared.state().unheard_ms = u64::try_from(sound.as_millis()).unwrap_or(u64::MAX);
    }

    /// The last sentence that it has begun to speak, which may be far ahead of what is heard.
    pub fn begun(&self) -> Option<usize> {
        self.shared.state().begun
    }

    /// Ends it without waiting. The engine leaves off in the middle of what it is saying, and
    /// what was ready is thrown away.
    pub fn stop(&self) {
        self.shared.stop.ask();
        self.shared.state().ready.clear();
        self.shared.changed.notify_all();
    }

    /// Whether its thread has ended.
    pub fn has_ended(&self) -> bool {
        self.worker.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Narration {
    fn drop(&mut self) {
        self.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Held by the thread while it works: nobody is to wait for it when it has ended, however that
/// was.
struct Working(Arc<Shared>);

impl Drop for Working {
    fn drop(&mut self) {
        self.0.state().finished = true;
        self.0.changed.notify_all();
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until another sentence is to be spoken. False when it is to stop.
    fn wait_until_wanted(&self, ahead: Ahead) -> bool {
        let is_enough = |state: &mut State| !self.stop.is_asked() && state.is_ahead(ahead);
        drop(self.changed.wait_while(self.state(), is_enough).unwrap_or_else(PoisonError::into_inner));
        !self.stop.is_asked()
    }

    fn say(
        &self,
        engine: &dyn SpeechEngine,
        sentences: &[Sentence],
        sentence: usize,
        voice: &str,
        speed: Speed,
    ) -> Result<(), SpeechError> {
        let next = rest_of_paragraph(sentences, sentence, |one| one.text.as_str(), |one| one.goes_on);
        let mut speaking = engine.begin_among(&sentences[sentence].text, &next, voice, speed)?;
        loop {
            let patience = self.state().patience();
            let Some(piece) = speaking.next(patience, &self.stop)? else { return Ok(()) };
            self.put(Prepared { sentence, result: Ok(piece) });
        }
    }

    fn put(&self, prepared: Prepared) {
        let mut state = self.state();
        if self.stop.is_asked() {
            return;
        }
        state.ready.push_back(prepared);
        drop(state);
        self.changed.notify_all();
    }
}

impl State {
    fn ready_ms(&self) -> u64 {
        self.ready.iter().map(Prepared::sound_ms).sum()
    }

    fn is_ahead(&self, ahead: Ahead) -> bool {
        self.ready.iter().filter(|prepared| prepared.ends_sentence()).count() > ahead.sentences
            && u128::from(self.ready_ms()) >= ahead.sound.as_millis()
    }

    /// How long the next piece may take. Not all of the time there is sound for: now and then
    /// the computer has something else to do as well.
    fn patience(&self) -> Duration {
        let ahead = Duration::from_millis(self.unheard_ms.saturating_add(self.ready_ms()));
        FIRST_WAIT.max(ahead / 10 * 7)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::{Speaking, Utterance, Voice};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Instant;

    /// Speaks instantly: one sample per letter. Fails on the word "fail".
    #[derive(Default)]
    struct Fake {
        spoken: AtomicUsize,
    }

    impl SpeechEngine for Fake {
        fn id(&self) -> &str {
            "fake"
        }
        fn sample_rate(&self) -> u32 {
            1000
        }
        fn voices(&self) -> &[Voice] {
            &[]
        }
        fn speak(&self, text: &str, voice: &str, _speed: Speed) -> Result<Utterance, SpeechError> {
            self.spoken.fetch_add(1, Ordering::SeqCst);
            if text == "fail" {
                return Err(SpeechError::UnknownVoice(voice.to_string()));
            }
            Ok(Utterance {
                samples: vec![0.0; text.len()],
                sample_rate: 1000,
                words: Vec::new(),
                skipped: Vec::new(),
            })
        }
    }

    fn alone(text: impl ToString) -> Sentence {
        Sentence { text: text.to_string(), goes_on: false }
    }

    fn texts(count: usize) -> Arc<[Sentence]> {
        (0..count).map(|n| alone("x".repeat(n + 1))).collect()
    }

    const LONG: Duration = Duration::from_secs(5);

    fn sentences(sentences: usize) -> Ahead {
        Ahead { sentences, sound: Duration::ZERO }
    }

    fn start(
        engine: Arc<dyn SpeechEngine>,
        sentences: Arc<[Sentence]>,
        first: usize,
        ahead: Ahead,
    ) -> Narration {
        Narration::start(engine, sentences, first, "v".to_string(), Speed::NORMAL, ahead)
    }

    #[test]
    fn sentences_come_in_order_and_then_it_is_finished() {
        let narration = start(Arc::new(Fake::default()), texts(5), 0, sentences(2));
        for expected in 0..5 {
            match narration.next(LONG) {
                Next::Ready(prepared) => {
                    assert_eq!(prepared.sentence, expected);
                    assert_eq!(
                        prepared.result.expect("the fake speaks").utterance.samples.len(),
                        expected + 1
                    );
                }
                other => panic!("expected sentence {expected}, got {other:?}"),
            }
        }
        assert!(matches!(narration.next(LONG), Next::Finished));
    }

    #[test]
    fn it_can_start_in_the_middle() {
        let narration = start(Arc::new(Fake::default()), texts(5), 3, sentences(2));
        let Next::Ready(prepared) = narration.next(LONG) else { panic!("expected a sentence") };
        assert_eq!(prepared.sentence, 3);
    }

    #[test]
    fn it_waits_when_it_is_far_enough_ahead() {
        let engine = Arc::new(Fake::default());
        let narration = start(engine.clone(), texts(50), 0, sentences(3));
        std::thread::sleep(Duration::from_millis(200));
        // Three wait in the queue and one more is spoken and held until there is room.
        assert_eq!(engine.spoken.load(Ordering::SeqCst), 4);
        assert_eq!(narration.begun(), Some(3));
        let Next::Ready(_) = narration.next(LONG) else { panic!("expected a sentence") };
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(engine.spoken.load(Ordering::SeqCst), 5);
    }

    #[test]
    fn a_sentence_that_fails_is_reported_and_the_next_one_follows() {
        let texts = said(&["one", "fail", "three"]);
        let narration = start(Arc::new(Fake::default()), texts, 0, sentences(2));
        let results: Vec<bool> = (0..3)
            .map(|_| match narration.next(LONG) {
                Next::Ready(prepared) => prepared.result.is_ok(),
                other => panic!("expected a sentence, got {other:?}"),
            })
            .collect();
        assert_eq!(results, [true, false, true]);
    }

    #[test]
    fn dropping_it_ends_the_work() {
        let engine = Arc::new(Fake::default());
        let narration = start(engine.clone(), texts(1000), 0, sentences(2));
        std::thread::sleep(Duration::from_millis(100));
        drop(narration);
        let spoken = engine.spoken.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(engine.spoken.load(Ordering::SeqCst), spoken, "nothing is spoken after the drop");
        assert!(spoken < 10);
    }

    #[test]
    fn nothing_to_say_is_finished_at_once() {
        let narration = start(Arc::new(Fake::default()), Arc::from([]), 0, sentences(2));
        assert!(matches!(narration.next(LONG), Next::Finished));
    }

    /// Says a sentence word by word, and every word takes as many seconds as it has letters.
    /// While it is held it stays in the middle of one, unless it is told to stop.
    #[derive(Default)]
    struct InPieces {
        /// Every word it began, with how long it was given for it.
        begun: Mutex<Vec<(String, Duration)>>,
        held: Mutex<bool>,
        freed: Arc<Condvar>,
    }

    impl InPieces {
        fn begun(&self) -> Vec<String> {
            self.begun.lock().unwrap().iter().map(|(word, _)| word.clone()).collect()
        }

        fn wait(&self, what: &str, there: impl Fn(&[String]) -> bool) {
            let deadline = Instant::now() + LONG;
            while !there(&self.begun()) {
                assert!(Instant::now() < deadline, "waited for {what} and saw {:?}", self.begun());
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        fn wait_for(&self, word: &str) {
            self.wait(word, |begun| begun.last().is_some_and(|last| last == word));
        }

        /// It has begun so many words, and begins no more.
        fn stays_at(&self, count: usize) {
            self.wait("the words", |begun| begun.len() >= count);
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(self.begun().len(), count);
        }
    }

    impl SpeechEngine for InPieces {
        fn id(&self) -> &str {
            "in pieces"
        }
        fn sample_rate(&self) -> u32 {
            1000
        }
        fn voices(&self) -> &[Voice] {
            &[]
        }
        fn speak(&self, _text: &str, _voice: &str, _speed: Speed) -> Result<Utterance, SpeechError> {
            panic!("somebody waits for it")
        }
        fn begin<'a>(
            &'a self,
            text: &str,
            _voice: &str,
            _speed: Speed,
        ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
            let words = text.split(' ').map(String::from).collect();
            Ok(Box::new(WordByWord { engine: self, words }))
        }
    }

    struct WordByWord<'a> {
        engine: &'a InPieces,
        words: VecDeque<String>,
    }

    impl Speaking for WordByWord<'_> {
        fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
            let Some(word) = self.words.pop_front() else { return Ok(None) };
            self.engine.begun.lock().unwrap().push((word.clone(), patience));
            let stopped = Arc::new(AtomicBool::new(false));
            let interrupt = {
                let (stopped, freed) = (stopped.clone(), self.engine.freed.clone());
                move || {
                    stopped.store(true, Ordering::SeqCst);
                    freed.notify_all();
                }
            };
            let waits = |held: &mut bool| *held && !stopped.load(Ordering::SeqCst);
            // Looked at again now and then: the interruption may come just before the wait.
            stop.during(interrupt, || {
                let mut held = self.engine.held.lock().unwrap();
                while waits(&mut held) {
                    held = self.engine.freed.wait_timeout(held, Duration::from_millis(5)).unwrap().0;
                }
            });
            if stop.is_asked() {
                return Err(SpeechError::Stopped);
            }
            if word == "fail" {
                return Err(SpeechError::Model("it would not".to_string()));
            }
            let samples = vec![0.0; 1000 * word.len()];
            let left: usize = self.words.iter().map(String::len).sum();
            Ok(Some(Piece {
                utterance: Utterance { samples, sample_rate: 1000, words: Vec::new(), skipped: Vec::new() },
                rest_ms: (!self.words.is_empty()).then_some(1000 * left as u32),
            }))
        }
    }

    fn said(texts: &[&str]) -> Arc<[Sentence]> {
        texts.iter().map(alone).collect()
    }

    /// The sentence of what comes next, how long it is in seconds, and whether it is the end of
    /// the sentence. Without a length it has failed.
    fn next(narration: &Narration) -> (usize, Option<u32>, bool) {
        match narration.next(LONG) {
            Next::Ready(prepared) => {
                let ends = prepared.ends_sentence();
                (
                    prepared.sentence,
                    prepared.result.ok().map(|piece| piece.utterance.duration_ms() / 1000),
                    ends,
                )
            }
            other => panic!("expected a piece, got {other:?}"),
        }
    }

    #[test]
    fn a_sentence_comes_piece_by_piece_and_one_that_fails_ends_there() {
        let texts = said(&["a bb ccc", "dddd fail eeeee", "f"]);
        let narration = start(Arc::new(InPieces::default()), texts, 0, sentences(9));
        let got: Vec<_> = (0..6).map(|_| next(&narration)).collect();
        assert_eq!(
            got,
            [
                (0, Some(1), false),
                (0, Some(2), false),
                (0, Some(3), true),
                (1, Some(4), false),
                (1, None, true),
                (2, Some(1), true)
            ]
        );
        assert!(matches!(narration.next(LONG), Next::Finished));
    }

    #[test]
    fn the_first_piece_is_there_before_the_second_is_made() {
        let engine = Arc::new(InPieces::default());
        let narration = start(engine.clone(), said(&["aa bb"]), 0, sentences(1));
        engine.wait_for("bb");
        *engine.held.lock().unwrap() = true;
        assert_eq!(next(&narration), (0, Some(2), false));
        *engine.held.lock().unwrap() = false;
    }

    #[test]
    fn a_piece_may_take_as_long_as_there_is_something_to_hear() {
        let engine = Arc::new(InPieces::default());
        let texts = said(&["a aaaaaaaaa", "b", "c", "d"]);
        let narration = start(engine.clone(), texts, 0, sentences(1));
        engine.wait_for("b");
        assert_eq!(next(&narration).1, Some(1));
        // All of the ten seconds that were made are said to be heard, and one is made of "b".
        assert_eq!(next(&narration).1, Some(9));
        engine.wait_for("c");
        narration.note_unheard(Duration::ZERO);
        assert_eq!(next(&narration).1, Some(1));
        engine.wait_for("d");
        let given: Vec<Duration> = engine.begun.lock().unwrap().iter().map(|(_, given)| *given).collect();
        assert_eq!(given[0], FIRST_WAIT, "nothing is ready yet");
        assert_eq!(given[1], FIRST_WAIT, "and one second is little");
        assert_eq!(given[2], Duration::from_secs(7));
        assert_eq!(given[4], FIRST_WAIT, "the listener has caught up");
    }

    #[test]
    fn dropping_it_does_not_wait_for_what_is_being_said() {
        let engine = Arc::new(InPieces::default());
        *engine.held.lock().unwrap() = true;
        let narration = start(engine.clone(), said(&["a b", "c"]), 0, sentences(3));
        engine.wait_for("a");
        assert!(!narration.has_ended());
        drop(narration);
        assert_eq!(engine.begun(), ["a"], "nothing more is begun");
    }

    #[test]
    fn a_stopped_one_has_nothing_more_to_give_and_ends_by_itself() {
        let engine = Arc::new(InPieces::default());
        let narration = start(engine.clone(), said(&["a b c", "d"]), 0, sentences(3));
        engine.wait_for("d");
        narration.stop();
        let deadline = Instant::now() + LONG;
        while !narration.has_ended() {
            assert!(Instant::now() < deadline, "it goes on");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(narration.next(Duration::ZERO), Next::Finished));
    }

    #[test]
    fn short_sentences_are_made_ready_until_there_is_enough_to_hear() {
        let engine = Arc::new(InPieces::default());
        let ahead = Ahead { sentences: 1, sound: Duration::from_secs(5) };
        let narration = start(engine.clone(), said(&["a"; 20]), 0, ahead);
        engine.stays_at(5);
        next(&narration);
        engine.stays_at(6);

        let engine = Arc::new(InPieces::default());
        let _narration = start(engine.clone(), said(&["aaaaaaaaa"; 20]), 0, ahead);
        // One is ready, and the next is there when it is taken.
        engine.stays_at(2);
    }

    #[test]
    fn an_engine_is_told_what_comes_after_a_sentence_in_its_paragraph() {
        #[derive(Default)]
        struct Listens(Mutex<Vec<String>>);
        impl SpeechEngine for Listens {
            fn id(&self) -> &str {
                "listens"
            }
            fn sample_rate(&self) -> u32 {
                1000
            }
            fn voices(&self) -> &[Voice] {
                &[]
            }
            fn speak(&self, _: &str, _: &str, _: Speed) -> Result<Utterance, SpeechError> {
                Ok(Utterance::nothing(1000))
            }
            fn begin_among<'a>(
                &'a self,
                text: &str,
                next: &[&str],
                voice: &str,
                speed: Speed,
            ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
                self.0.lock().unwrap().push(format!("{text}: {}", next.join(" ")));
                self.begin(text, voice, speed)
            }
        }
        let sentence = |(text, goes_on): (&str, bool)| Sentence { text: text.to_string(), goes_on };
        let two_paragraphs =
            [("a", true), ("b", true), ("c", false), ("d", true), ("e", false)].map(sentence);
        let engine = Arc::new(Listens::default());
        let narration = start(engine.clone(), Arc::new(two_paragraphs), 1, sentences(9));
        while !matches!(narration.next(LONG), Next::Finished) {}
        assert_eq!(*engine.0.lock().unwrap(), ["b: c", "c: ", "d: e", "e: "]);
    }

    #[test]
    fn an_engine_that_breaks_leaves_nobody_waiting() {
        // It does not know how to speak a sentence whole, and is made to panic by it.
        struct Broken;
        impl SpeechEngine for Broken {
            fn id(&self) -> &str {
                "broken"
            }
            fn sample_rate(&self) -> u32 {
                1000
            }
            fn voices(&self) -> &[Voice] {
                &[]
            }
            fn speak(&self, _: &str, _: &str, _: Speed) -> Result<Utterance, SpeechError> {
                panic!("made to")
            }
        }
        let narration = start(Arc::new(Broken), texts(3), 0, sentences(2));
        assert!(matches!(narration.next(LONG), Next::Finished));
    }
}
