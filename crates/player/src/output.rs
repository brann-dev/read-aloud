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
    /// Throws every sound away, the one being heard too.
    fn clear(&mut self);
    /// False once the device has gone, such as headphones pulled out: open another.
    fn healthy(&self) -> bool;
}

/// Plays nothing, at the right pace: a sound takes as long as it would through speakers,
/// or `speed` times shorter.
#[derive(Debug)]
pub struct Silent {
    speed: f64,
    sounds: VecDeque<Duration>,
    /// How much of the first sound had been played at `since`.
    played: Duration,
    /// When `played` was true. `None` while paused.
    since: Option<Instant>,
}

impl Silent {
    pub fn new(speed: f64) -> Self {
        Self {
            speed: speed.max(0.001),
            sounds: VecDeque::new(),
            played: Duration::ZERO,
            since: Some(Instant::now()),
        }
    }

    /// Brings `sounds` and `played` up to this moment.
    fn settle(&mut self) {
        let Some(since) = self.since else { return };
        let now = Instant::now();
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
            self.since = Some(Instant::now());
        }
    }

    fn clear(&mut self) {
        self.sounds.clear();
        self.played = Duration::ZERO;
        if self.since.is_some() {
            self.since = Some(Instant::now());
        }
    }

    fn healthy(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    #[test]
    fn sounds_end_one_after_another() {
        let mut output = Silent::new(10.0);
        output.append(vec![0.0; 1000], 1000); // one second, so 100 ms at ten times the speed
        output.append(vec![0.0; 1000], 1000);
        assert_eq!(output.waiting(), 2);
        wait(130);
        assert_eq!(output.waiting(), 1);
        assert!(output.position() < Duration::from_millis(900), "the position is in the second sound");
        wait(100);
        assert_eq!(output.waiting(), 0);
        assert_eq!(output.position(), Duration::ZERO);
    }

    #[test]
    fn nothing_moves_while_it_is_paused() {
        let mut output = Silent::new(10.0);
        output.append(vec![0.0; 1000], 1000);
        wait(30);
        output.pause();
        let position = output.position();
        wait(150);
        assert_eq!(output.position(), position);
        assert_eq!(output.waiting(), 1);
        output.resume();
        wait(100);
        assert_eq!(output.waiting(), 0);
    }

    #[test]
    fn clearing_throws_everything_away() {
        let mut output = Silent::new(1.0);
        output.append(vec![0.0; 5000], 1000);
        output.append(vec![0.0; 5000], 1000);
        output.clear();
        assert_eq!(output.waiting(), 0);
        assert_eq!(output.position(), Duration::ZERO);
    }
}
