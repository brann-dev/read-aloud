//! How fast this computer speaks, learned from what it has spoken.

use std::time::Duration;

use crate::speech::Speed;

/// How long a sound takes to say at normal speed, more or less, whatever the voice.
const SOUND_SECONDS: f64 = 0.057;
/// The silence that Kokoro puts around whatever it says costs as much work as so many sounds.
const SILENCE: usize = 14;
/// It goes by the last few pieces, and by the one in the middle of them: when the computer was
/// busy with something else for one of them that does not count, and when it stays so it does.
const REMEMBERED: usize = 3;

/// The work follows the length of the audio and nothing else, within a sixth either way: a
/// piece of 20 sounds costs as much for each as one of 380, and at twice the speed half.
#[derive(Debug, Default)]
pub(crate) struct Pace {
    /// Seconds of work for one sound at normal speed, the latest last.
    each: Vec<f64>,
}

impl Pace {
    /// So many sounds took this long to make.
    pub(crate) fn note(&mut self, sounds: usize, speed: Speed, work: Duration) {
        if self.each.len() == REMEMBERED {
            self.each.remove(0);
        }
        self.each.push(work.as_secs_f64() * speed.factor() / (sounds + SILENCE) as f64);
    }

    /// How many sounds can be made in this time. None while nothing has been spoken yet.
    pub(crate) fn sounds_in(&self, time: Duration, speed: Speed) -> usize {
        let Some(each) = self.each() else { return 0 };
        // More than there is room for in any number is as good as all.
        let sounds = time.as_secs_f64() * speed.factor() / each.max(f64::MIN_POSITIVE);
        (sounds as usize).saturating_sub(SILENCE)
    }

    /// How many sounds are heard, at whatever speed, while so many others are made.
    pub(crate) fn heard_while_making(&self, sounds: usize) -> usize {
        self.each().map_or(0, |each| ((sounds + SILENCE) as f64 * each / SOUND_SECONDS).ceil() as usize)
    }

    fn each(&self) -> Option<f64> {
        let mut each = self.each.clone();
        each.sort_unstable_by(f64::total_cmp);
        each.get(each.len() / 2).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speed(factor: f64) -> Speed {
        Speed::try_from(factor).expect("it is one of the speeds")
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn what_was_made_says_how_much_can_be_made() {
        let mut pace = Pace::default();
        assert_eq!(pace.sounds_in(SECOND, Speed::NORMAL), 0, "nothing is known yet");
        pace.note(86, Speed::NORMAL, SECOND);
        assert_eq!(pace.sounds_in(SECOND, Speed::NORMAL), 86);
        assert_eq!(pace.sounds_in(3 * SECOND, Speed::NORMAL), 286, "the silence is there only once");
        assert_eq!(pace.sounds_in(SECOND, speed(2.0)), 186);
        assert_eq!(pace.sounds_in(SECOND / 100, Speed::NORMAL), 0);
        assert!(pace.sounds_in(Duration::MAX, speed(2.0)) > 1_000_000);

        let mut fast = Pace::default();
        fast.note(186, speed(2.0), SECOND);
        assert_eq!(fast.sounds_in(SECOND, Speed::NORMAL), 86, "at whatever speed it was learned");
    }

    #[test]
    fn one_piece_for_which_the_computer_was_busy_changes_nothing_and_a_second_does() {
        let mut pace = Pace::default();
        for _ in 0..9 {
            pace.note(86, Speed::NORMAL, SECOND);
        }
        pace.note(86, Speed::NORMAL, 4 * SECOND);
        assert_eq!(pace.sounds_in(4 * SECOND, Speed::NORMAL), 386);
        pace.note(86, Speed::NORMAL, 4 * SECOND);
        assert_eq!(pace.sounds_in(4 * SECOND, Speed::NORMAL), 86);
    }

    #[test]
    fn a_slow_computer_needs_a_longer_beginning_to_have_the_rest_in_time() {
        let mut pace = Pace::default();
        assert_eq!(pace.heard_while_making(86), 0);
        // A hundred sounds, the silence among them, in 5.7 s: as long as they take to say.
        pace.note(86, Speed::NORMAL, Duration::from_millis(5700));
        assert_eq!(pace.heard_while_making(86), 100);
        let mut fast = Pace::default();
        fast.note(86, speed(2.0), Duration::from_millis(285));
        assert_eq!(fast.heard_while_making(86), 10);
    }

    #[test]
    fn work_that_took_no_time_is_no_trouble() {
        let mut pace = Pace::default();
        pace.note(0, Speed::NORMAL, Duration::ZERO);
        assert!(pace.sounds_in(SECOND, Speed::NORMAL) > 1_000_000);
        assert_eq!(pace.heard_while_making(86), 0);
    }
}
