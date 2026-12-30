//! The sleep timer: the reading pauses by itself, where a sentence or a chapter ends.
//!
//! It counts what is heard and not the time that passes, so it stands still through a pause
//! and while a sentence is waited for.

use std::time::Duration;

/// When the reading is to pause by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    /// When so much more has been heard: at the end of the sentence that is being said then.
    After(Duration),
    /// Where the chapter ends that is being heard.
    EndOfChapter,
}

/// A sleep timer that is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SleepTimer {
    /// What it was set to.
    pub set: Sleep,
    /// How many minutes of listening are left, with the one that has begun counted whole.
    /// `None` for the end of a chapter.
    pub minutes_left: Option<u32>,
}

const MINUTE_MS: u64 = 60_000;
/// How much quieter the voice gets over the last minute, evenly to the ear. Not down to
/// nothing: the last sentence is said to its end, and somebody may be awake to hear it.
const FADE_DB: f32 = 30.0;

/// The timer as the player keeps it.
#[derive(Debug)]
pub(crate) struct Countdown {
    set: Sleep,
    /// How much was left when the sentence began that is being heard. How far into that
    /// sentence the voice is, is for the output to say.
    left_ms: u64,
}

impl Countdown {
    /// Set when `position_ms` of the sentence being heard had been said.
    pub fn new(set: Sleep, position_ms: u32) -> Self {
        let left_ms = match set {
            Sleep::After(time) => u64::try_from(time.as_millis()).unwrap_or(u64::MAX),
            Sleep::EndOfChapter => 0,
        };
        Self { set, left_ms: left_ms.saturating_add(u64::from(position_ms)) }
    }

    /// A sentence of this length has been heard to its end.
    pub fn sentence_ended(&mut self, duration_ms: u32) {
        self.left_ms = self.left_ms.saturating_sub(u64::from(duration_ms));
    }

    /// So much of a sentence has been heard, and it is left there. Something always stays:
    /// whoever goes elsewhere in the last sentence is awake, and hears one there.
    pub fn sentence_left(&mut self, position_ms: u32) {
        self.left_ms = self.left_ms.saturating_sub(u64::from(position_ms)).max(1);
    }

    /// Whether the time is over once so much has been heard since the sentence began.
    pub fn is_over_after(&self, ms: u64) -> bool {
        matches!(self.set, Sleep::After(_)) && self.left_ms <= ms
    }

    pub fn ends_with_chapter(&self) -> bool {
        self.set == Sleep::EndOfChapter
    }

    /// Whether anything is left for it to do once the text has been heard to its end.
    pub fn outlasts_the_text(&self) -> bool {
        !self.ends_with_chapter() && !self.is_over_after(0)
    }

    pub fn timer(&self, position_ms: u32) -> SleepTimer {
        let minutes = self.left_ms.saturating_sub(u64::from(position_ms)).div_ceil(MINUTE_MS).max(1);
        let minutes_left =
            matches!(self.set, Sleep::After(_)).then(|| u32::try_from(minutes).unwrap_or(u32::MAX));
        SleepTimer { set: self.set, minutes_left }
    }

    /// How loud the voice is to be, 1 for as it is.
    pub fn volume(&self, position_ms: u32) -> f32 {
        let left_ms = self.left_ms.saturating_sub(u64::from(position_ms));
        if self.ends_with_chapter() || left_ms >= MINUTE_MS {
            return 1.0;
        }
        let gone = 1.0 - left_ms as f32 / MINUTE_MS as f32;
        10_f32.powf(-FADE_DB * gone / 20.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(seconds: u64, position_ms: u32) -> Countdown {
        Countdown::new(Sleep::After(Duration::from_secs(seconds)), position_ms)
    }

    #[test]
    fn minutes_are_counted_down_and_the_last_one_stays_until_it_is_over() {
        let mut countdown = seconds(900, 5000);
        let left = |countdown: &Countdown, position| countdown.timer(position).minutes_left;
        assert_eq!(left(&countdown, 5000), Some(15));
        assert_eq!(left(&countdown, 5000 + 59_999), Some(15));
        assert_eq!(left(&countdown, 5000 + 60_000), Some(14));
        countdown.sentence_ended(5000 + 60_000);
        assert_eq!(left(&countdown, 0), Some(14));
        countdown.sentence_ended(13 * 60_000);
        assert_eq!((left(&countdown, 0), left(&countdown, 90_000)), (Some(1), Some(1)));
        assert_eq!(Countdown::new(Sleep::EndOfChapter, 0).timer(0).minutes_left, None);
    }

    #[test]
    fn it_is_over_when_all_of_it_has_been_heard() {
        let mut countdown = seconds(10, 0);
        assert!(!countdown.is_over_after(9999));
        assert!(countdown.is_over_after(10_000));
        countdown.sentence_ended(12_000);
        assert!(countdown.is_over_after(0));
        countdown.sentence_left(500);
        assert!(!countdown.is_over_after(0), "there is one more sentence for somebody who is awake");
        assert!(!Countdown::new(Sleep::EndOfChapter, 0).is_over_after(u64::MAX));
    }

    #[test]
    fn the_last_minute_gets_quieter_evenly_and_never_silent() {
        let countdown = seconds(120, 0);
        let decibels = |position| 20.0 * countdown.volume(position).log10();
        assert_eq!(countdown.volume(60_000), 1.0);
        for (position, expected) in [(80_000, -10.0), (100_000, -20.0), (120_000, -30.0), (500_000, -30.0)] {
            assert!((decibels(position) - expected).abs() < 0.01, "{} at {position}", decibels(position));
        }
        assert_eq!(Countdown::new(Sleep::EndOfChapter, 0).volume(500_000), 1.0);
    }
}
