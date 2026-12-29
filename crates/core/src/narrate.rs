//! Preparing sentences ahead of the listener.
//!
//! A [`Narration`] speaks the sentences of a text one after another on a thread of its
//! own and hands them over in order. It stays a fixed number of sentences ahead and then
//! waits, so a long book does not fill the memory and a change of voice wastes little.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::speech::{SpeechEngine, SpeechError, Speed, Utterance};

/// One sentence, spoken or failed. A failed sentence does not end the narration: the
/// next one follows.
#[derive(Debug)]
pub struct Prepared {
    /// Which sentence, counted from 0 in the list the narration was started with.
    pub sentence: usize,
    pub result: Result<Utterance, SpeechError>,
}

/// What [`Narration::next`] found.
#[derive(Debug)]
pub enum Next {
    Ready(Prepared),
    /// The next sentence is still being spoken.
    NotYet,
    /// Every sentence has been handed over.
    Finished,
}

pub struct Narration {
    prepared: Option<Receiver<Prepared>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Narration {
    /// Starts speaking `sentences` from number `first`, in `voice` and at `speed`, keeping up
    /// to `ahead` finished sentences waiting.
    pub fn start(
        engine: Arc<dyn SpeechEngine>,
        sentences: Arc<[String]>,
        first: usize,
        voice: String,
        speed: Speed,
        ahead: usize,
    ) -> Self {
        let (sender, prepared) = sync_channel(ahead.max(1));
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let worker = std::thread::Builder::new()
            .name("narration".to_string())
            .spawn(move || {
                let speak = |text: &str| engine.speak(text, &voice, speed);
                speak_all(speak, &sentences, first, &sender, &stopped);
            })
            .ok();
        Self { prepared: Some(prepared), stop, worker }
    }

    /// The next sentence, waiting up to `patience` for it.
    pub fn next(&self, patience: Duration) -> Next {
        let Some(prepared) = &self.prepared else {
            return Next::Finished;
        };
        match prepared.recv_timeout(patience) {
            Ok(prepared) => Next::Ready(prepared),
            Err(RecvTimeoutError::Timeout) => Next::NotYet,
            Err(RecvTimeoutError::Disconnected) => Next::Finished,
        }
    }
}

impl Drop for Narration {
    /// Ends the narration. The sentence being spoken at that moment is finished first,
    /// and thrown away.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        drop(self.prepared.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn speak_all(
    speak: impl Fn(&str) -> Result<Utterance, SpeechError>,
    sentences: &[String],
    first: usize,
    sender: &SyncSender<Prepared>,
    stop: &AtomicBool,
) {
    for (sentence, text) in sentences.iter().enumerate().skip(first) {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let result = speak(text);
        if stop.load(Ordering::SeqCst) || sender.send(Prepared { sentence, result }).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::Voice;
    use std::sync::atomic::AtomicUsize;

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

    fn texts(count: usize) -> Arc<[String]> {
        (0..count).map(|n| "x".repeat(n + 1)).collect()
    }

    const LONG: Duration = Duration::from_secs(5);

    #[test]
    fn sentences_come_in_order_and_then_it_is_finished() {
        let narration =
            Narration::start(Arc::new(Fake::default()), texts(5), 0, "v".to_string(), Speed::NORMAL, 2);
        for expected in 0..5 {
            match narration.next(LONG) {
                Next::Ready(prepared) => {
                    assert_eq!(prepared.sentence, expected);
                    assert_eq!(prepared.result.expect("the fake speaks").samples.len(), expected + 1);
                }
                other => panic!("expected sentence {expected}, got {other:?}"),
            }
        }
        assert!(matches!(narration.next(LONG), Next::Finished));
    }

    #[test]
    fn it_can_start_in_the_middle() {
        let narration =
            Narration::start(Arc::new(Fake::default()), texts(5), 3, "v".to_string(), Speed::NORMAL, 2);
        let Next::Ready(prepared) = narration.next(LONG) else { panic!("expected a sentence") };
        assert_eq!(prepared.sentence, 3);
    }

    #[test]
    fn it_waits_when_it_is_far_enough_ahead() {
        let engine = Arc::new(Fake::default());
        let narration = Narration::start(engine.clone(), texts(50), 0, "v".to_string(), Speed::NORMAL, 3);
        std::thread::sleep(Duration::from_millis(200));
        // Three wait in the queue and one more is spoken and held until there is room.
        assert_eq!(engine.spoken.load(Ordering::SeqCst), 4);
        let Next::Ready(_) = narration.next(LONG) else { panic!("expected a sentence") };
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(engine.spoken.load(Ordering::SeqCst), 5);
    }

    #[test]
    fn a_sentence_that_fails_is_reported_and_the_next_one_follows() {
        let sentences: Arc<[String]> = ["one", "fail", "three"].map(String::from).into();
        let narration =
            Narration::start(Arc::new(Fake::default()), sentences, 0, "v".to_string(), Speed::NORMAL, 2);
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
        let narration = Narration::start(engine.clone(), texts(1000), 0, "v".to_string(), Speed::NORMAL, 2);
        std::thread::sleep(Duration::from_millis(100));
        drop(narration);
        let spoken = engine.spoken.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(engine.spoken.load(Ordering::SeqCst), spoken, "nothing is spoken after the drop");
        assert!(spoken < 10);
    }

    #[test]
    fn nothing_to_say_is_finished_at_once() {
        let narration =
            Narration::start(Arc::new(Fake::default()), Arc::from([]), 0, "v".to_string(), Speed::NORMAL, 2);
        assert!(matches!(narration.next(LONG), Next::Finished));
    }
}
