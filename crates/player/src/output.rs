//! Where the sound goes. The player speaks to this, so that it can be tried without
//! speakers and without anyone having to listen.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The sound could not be played.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OutputError {
    #[error("no speakers or headphones were found: {0}")]
    NoDevice(String),
}

/// Something that plays sounds one after another.
pub trait Output {
    /// Adds a sound behind those that are waiting. It plays when its turn comes.
    fn append(&mut self, samples: Vec<f32>, sample_rate: u32);
    /// How many sounds have not finished: the one being heard and those behind it.
    fn waiting(&mut self) -> usize;
    /// How far into the sound being heard.
    fn position(&mut self) -> Duration;
    fn pause(&mut self);
    fn resume(&mut self);
    /// How loud everything is from now on, also what waits: 1 for as it was made. It starts
    /// at that.
    fn set_volume(&mut self, volume: f32);
    /// Throws every sound away, the one being heard too.
    fn clear(&mut self);
    /// False once the device has gone, such as headphones pulled out: open another.
    fn healthy(&self) -> bool;
}

/// What time it is.
pub type Clock = Box<dyn Fn() -> Instant + Send>;

/// Plays nothing, at the right pace: a sound takes as long as it would through speakers,
/// or `speed` times shorter.
pub struct Silent {
    speed: f64,
    sounds: VecDeque<Duration>,
    /// How much of the first sound had been played at `since`.
    played: Duration,
    /// When `played` was true. `None` while paused.
    since: Option<Instant>,
    clock: Clock,
}

impl Silent {
    pub fn new(speed: f64) -> Self {
        Self::with_clock(speed, Box::new(Instant::now))
    }

    /// With a clock other than the computer's, for a test that moves the time itself.
    pub fn with_clock(speed: f64, clock: Clock) -> Self {
        Self {
            speed: speed.max(0.001),
            sounds: VecDeque::new(),
            played: Duration::ZERO,
            since: Some(clock()),
            clock,
        }
    }

    /// Brings `sounds` and `played` up to this moment.
    fn settle(&mut self) {
        let Some(since) = self.since else { return };
        let now = (self.clock)();
        let mut played = self.played + now.duration_since(since).mul_f64(self.speed);
        while let Some(&length) = self.sounds.front() {
            if played < length {
                break;
            }
            played -= length;
            self.sounds.pop_front();
        }
        self.played = if self.sounds.is_empty() { Duration::ZERO } else { played };
        self.since = Some(now);
    }
}

impl Output for Silent {
    fn append(&mut self, samples: Vec<f32>, sample_rate: u32) {
        self.settle();
        let seconds = samples.len() as f64 / f64::from(sample_rate.max(1));
        self.sounds.push_back(Duration::from_secs_f64(seconds));
    }

    fn waiting(&mut self) -> usize {
        self.settle();
        self.sounds.len()
    }

    fn position(&mut self) -> Duration {
        self.settle();
        self.played
    }

    fn pause(&mut self) {
        self.settle();
        self.since = None;
    }

    fn resume(&mut self) {
        if self.since.is_none() {
            self.since = Some((self.clock)());
        }
    }

    fn set_volume(&mut self, _volume: f32) {}

    fn clear(&mut self) {
        self.sounds.clear();
        self.played = Duration::ZERO;
        if self.since.is_some() {
            self.since = Some((self.clock)());
        }
    }

    fn healthy(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A clock that stands still until it is moved, so that nothing here depends on how
    /// long the computer takes over a line.
    struct Hand(Arc<Mutex<Instant>>);

    impl Hand {
        fn new() -> Self {
            Self(Arc::new(Mutex::new(Instant::now())))
        }

        fn forward(&self, ms: u64) {
            *self.0.lock().unwrap() += Duration::from_millis(ms);
        }

        /// An output that goes by this clock, ten times faster than speakers.
        fn output(&self) -> Silent {
            let at = self.0.clone();
            Silent::with_clock(10.0, Box::new(move || *at.lock().unwrap()))
        }
    }

    #[test]
    fn sounds_end_one_after_another() {
        let hand = Hand::new();
        let mut output = hand.output();
        output.append(vec![0.0; 1000], 1000); // one second, so 100 ms at ten times the speed
        output.append(vec![0.0; 1000], 1000);
        assert_eq!(output.waiting(), 2);
        hand.forward(130);
        assert_eq!(output.waiting(), 1);
        assert_eq!(output.position(), Duration::from_millis(300), "the position is in the second sound");
        hand.forward(100);
        assert_eq!(output.waiting(), 0);
        assert_eq!(output.position(), Duration::ZERO);
    }

    #[test]
    fn nothing_moves_while_it_is_paused() {
        let hand = Hand::new();
        let mut output = hand.output();
        output.append(vec![0.0; 1000], 1000);
        hand.forward(30);
        output.pause();
        assert_eq!(output.position(), Duration::from_millis(300));
        hand.forward(150);
        assert_eq!(output.position(), Duration::from_millis(300));
        assert_eq!(output.waiting(), 1);
        output.resume();
        hand.forward(100);
        assert_eq!(output.waiting(), 0);
    }

    #[test]
    fn clearing_throws_everything_away() {
        let hand = Hand::new();
        let mut output = hand.output();
        output.append(vec![0.0; 5000], 1000);
        output.append(vec![0.0; 5000], 1000);
        hand.forward(20);
        output.clear();
        assert_eq!(output.waiting(), 0);
        assert_eq!(output.position(), Duration::ZERO);
    }

    #[test]
    fn the_real_clock_is_what_it_goes_by_otherwise() {
        let mut output = Silent::new(1000.0);
        output.append(vec![0.0; 1000], 1000); // a second, so a millisecond here
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(output.waiting(), 0);
    }
}
