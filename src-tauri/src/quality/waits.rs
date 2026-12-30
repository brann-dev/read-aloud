//! Whether the reading had to wait for the voice, by itself and again and again.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use readaloud_player::Status;

/// One wait can have any reason. So many of them within [`LATELY`] say that the computer is too slow
/// for what speaks.
const MANY: usize = 2;
const LATELY: Duration = Duration::from_secs(300);

#[derive(Debug, Default)]
pub struct Waits {
    /// Something has been heard since the listener last asked for anything.
    flowing: bool,
    /// When each began, the last one last.
    at: VecDeque<Instant>,
    never_mind: bool,
}

impl Waits {
    /// What is waited for next was asked for: a jump, another voice.
    pub fn asked(&mut self) {
        self.flowing = false;
    }

    pub fn hear(&mut self, status: &Status, now: Instant) {
        self.at.retain(|at| now.saturating_duration_since(*at) < LATELY);
        match status {
            Status::Playing(_) => self.flowing = true,
            Status::Preparing { .. } if self.flowing => {
                self.flowing = false;
                self.at.push_back(now);
            }
            Status::Preparing { .. } => {}
            Status::Idle | Status::Paused(_) | Status::Finished | Status::Failed { .. } => {
                self.flowing = false;
            }
        }
    }

    pub fn are_many(&self) -> bool {
        !self.never_mind && self.at.len() >= MANY
    }

    /// Nobody wants to hear of them any more.
    pub fn never_mind(&mut self) {
        self.never_mind = true;
    }
}

#[cfg(test)]
mod tests {
    use readaloud_player::Spoken;

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);
    const WAITING: Status = Status::Preparing { sentence: 1 };

    fn playing() -> Status {
        Status::Playing(Spoken { sentence: 0, position_ms: 0, duration_ms: 1000, words: Vec::new() })
    }

    #[test]
    fn two_waits_within_minutes_are_many_and_one_is_not() {
        let (mut waits, start) = (Waits::default(), Instant::now());
        // Play, and the first sentence: that is waited for on any computer.
        waits.hear(&WAITING, start);
        waits.hear(&playing(), start + SECOND);
        waits.hear(&WAITING, start + 60 * SECOND);
        assert!(!waits.are_many());
        // Said twice it is still one.
        waits.hear(&WAITING, start + 61 * SECOND);
        assert!(!waits.are_many());
        waits.hear(&playing(), start + 62 * SECOND);
        waits.hear(&WAITING, start + 90 * SECOND);
        assert!(waits.are_many());
        waits.hear(&playing(), start + 500 * SECOND);
        assert!(!waits.are_many(), "it keeps up again");
    }

    #[test]
    fn what_was_asked_for_is_no_sign_of_anything() {
        let (mut waits, now) = (Waits::default(), Instant::now());
        for _ in 0..5 {
            waits.hear(&playing(), now);
            waits.asked();
            waits.hear(&WAITING, now);
        }
        assert!(!waits.are_many());
    }

    #[test]
    fn whoever_does_not_mind_hears_no_more_of_it() {
        let (mut waits, now) = (Waits::default(), Instant::now());
        waits.never_mind();
        for _ in 0..5 {
            waits.hear(&playing(), now);
            waits.hear(&WAITING, now);
        }
        assert!(!waits.are_many());
    }
}
