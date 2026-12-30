//! Telling a speech engine to leave off, also in the middle of what it is doing.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Nobody wants the speech any more, once this has been [asked](Stop::ask). It stays so.
#[derive(Default)]
pub struct Stop {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    asked: bool,
    /// Breaks off the work that is being done now.
    interrupt: Option<Box<dyn FnOnce() + Send>>,
}

impl Stop {
    /// Returns at once: whoever works ends as soon as it can.
    pub fn ask(&self) {
        let interrupt = {
            let mut state = self.state();
            state.asked = true;
            state.interrupt.take()
        };
        if let Some(interrupt) = interrupt {
            interrupt();
        }
    }

    pub fn is_asked(&self) -> bool {
        self.state().asked
    }

    /// Does `work`. If it is asked to stop meanwhile, `interrupt` is called, on the thread of
    /// whoever asks. `None`, and nothing is done, when that was before it began.
    pub fn during<T>(
        &self,
        interrupt: impl FnOnce() + Send + 'static,
        work: impl FnOnce() -> T,
    ) -> Option<T> {
        {
            let mut state = self.state();
            if state.asked {
                return None;
            }
            state.interrupt = Some(Box::new(interrupt));
        }
        let done = work();
        self.state().interrupt = None;
        Some(done)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

    #[test]
    fn what_is_being_done_is_broken_off_when_it_is_asked_to_stop() {
        let stop = Stop::default();
        let (interrupt, interrupted) = channel();
        let (begin, begun) = channel();
        std::thread::scope(|scope| {
            let stop = &stop;
            let work = scope.spawn(move || {
                stop.during(
                    move || interrupt.send(()).expect("the work waits for it"),
                    || {
                        begin.send(()).expect("the test waits for it");
                        interrupted.recv_timeout(Duration::from_secs(20)).is_ok()
                    },
                )
            });
            begun.recv().expect("the work begins");
            assert!(!stop.is_asked());
            stop.ask();
            assert_eq!(work.join().expect("nothing panics"), Some(true));
        });
        assert!(stop.is_asked());
    }

    #[test]
    fn nothing_is_begun_after_that_and_what_was_done_before_is_left_alone() {
        let stop = Stop::default();
        assert_eq!(stop.during(|| panic!("nobody has asked"), || 1), Some(1));
        stop.ask();
        assert_eq!(stop.during(|| panic!("nothing is being done"), || 2), None);
        stop.ask();
    }
}
