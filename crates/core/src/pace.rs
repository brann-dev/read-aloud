//! How fast speech is made, from how long the last sentences took.

/// How much the last sentences are to count: when this much has been made, half of it is let go,
/// so that a computer that gets busy, or free, is noticed within a few minutes of speech.
const REMEMBERED_MS: f64 = 240_000.0;
/// Less than this says nothing: the first sentences are slower than the others.
const ENOUGH_MS: f64 = 8_000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pace {
    made_ms: f64,
    took_ms: f64,
}

impl Pace {
    /// So much speech was made in so much time.
    pub fn note(&mut self, made_ms: u64, took_ms: u64) {
        self.made_ms += made_ms as f64;
        self.took_ms += took_ms as f64;
        if self.made_ms > REMEMBERED_MS {
            self.made_ms /= 2.0;
            self.took_ms /= 2.0;
        }
    }

    /// How long it takes to make this much. `None` until enough has been made to tell.
    pub fn time_for(&self, speech_ms: u64) -> Option<u64> {
        self.share().map(|share| (speech_ms as f64 * share).round() as u64)
    }

    /// The time that the work takes of the time that is listened: under 1 the computer keeps up.
    /// `None` until enough has been made to tell.
    pub fn share(&self) -> Option<f64> {
        (self.made_ms >= ENOUGH_MS).then_some(self.took_ms / self.made_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tells_how_long_something_takes_once_enough_was_made() {
        let mut pace = Pace::default();
        assert_eq!(pace.time_for(1000), None);
        pace.note(4000, 1000);
        assert_eq!(pace.time_for(1000), None, "one short sentence tells nothing");
        pace.note(4000, 1000);
        assert_eq!(pace.time_for(60_000), Some(15_000));
        assert_eq!(pace.share(), Some(0.25));
    }

    #[test]
    fn the_last_minutes_count_more_than_what_was_before() {
        let mut pace = Pace::default();
        for _ in 0..1000 {
            pace.note(5000, 100);
        }
        for _ in 0..100 {
            pace.note(5000, 1000);
        }
        let took = pace.time_for(5000).expect("enough was made");
        assert!((800..=1000).contains(&took), "{took} ms, and it is a second by now");
    }
}
