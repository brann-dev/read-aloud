//! Speech made faster or slower with its pitch kept, for an engine that knows one pace only.
//!
//! The sound is taken apart into pieces of 24 ms that overlap by half and are laid closer together or
//! further apart (WSOLA). Each is looked for near the place where it is due: there, within 8 ms either
//! way, where it goes on best from the one before, so that the waves of the voice meet and nothing
//! hums or doubles. That reach is a period and more of the lowest voices.
//!
//! It takes the sound as it is made. What it returns is as if all of it had been there at once.

/// A piece is twice this long.
const HALF_MS: usize = 12;
const REACH_MS: usize = 8;
/// The search looks at every so-manieth sample first, and then around the best.
const COARSE: usize = 4;

pub(crate) struct Stretch {
    factor: f64,
    half: usize,
    reach: usize,
    /// How loud a piece is on its way up; on the way down it is the rest to 1.
    rise: Vec<f32>,
    /// The sound from sample `begins` on: what is behind that is not needed any more.
    sound: Vec<f32>,
    begins: usize,
    /// Where the last piece was taken from. `None` before the first.
    last: Option<usize>,
    pieces: usize,
}

impl Stretch {
    pub(crate) fn new(factor: f64, rate: u32) -> Self {
        let samples = |ms: usize| rate as usize * ms / 1000;
        let half = samples(HALF_MS).max(COARSE);
        let rise = |at: usize| 0.5 - 0.5 * (std::f32::consts::PI * (at as f32 + 0.5) / half as f32).cos();
        Self {
            factor,
            half,
            reach: samples(REACH_MS),
            rise: (0..half).map(rise).collect(),
            sound: Vec::new(),
            begins: 0,
            last: None,
            pieces: 0,
        }
    }

    /// Goes on with more of the sound, and gives what can be told of the result. That is some 40 ms
    /// behind.
    pub(crate) fn add(&mut self, sound: &[f32]) -> Vec<f32> {
        self.sound.extend_from_slice(sound);
        let mut out = Vec::with_capacity((sound.len() as f64 / self.factor) as usize + 2 * self.half);
        let mut end = self.begins + self.sound.len();
        // The piece, and as much again after it for the one that is compared with it.
        while self.due() + self.reach + 2 * self.half <= end
            && self.last.is_none_or(|last| last + 3 * self.half <= end)
        {
            self.take(&mut out);
            end = self.begins + self.sound.len();
        }
        self.forget();
        out
    }

    /// The rest, when all of the sound was given.
    pub(crate) fn finish(mut self) -> Vec<f32> {
        let whole = self.begins + self.sound.len();
        let wanted = (whole as f64 / self.factor).round() as usize;
        let given = self.pieces * self.half;
        let mut out = Vec::new();
        // With silence behind it, of which nothing is left in the end.
        self.sound.resize(self.sound.len() + 4 * self.half + 2 * self.reach, 0.0);
        while given + out.len() < wanted {
            self.take(&mut out);
        }
        out.truncate(wanted.saturating_sub(given));
        out
    }

    /// Where the next piece would begin if it did not have to fit.
    fn due(&self) -> usize {
        ((self.pieces * self.half) as f64 * self.factor).round() as usize
    }

    /// Lays the next piece: half of it over the end of the last one, which is given out by that.
    fn take(&mut self, out: &mut Vec<f32>) {
        let half = self.half;
        let Some(last) = self.last else {
            out.extend((0..half).map(|at| self.at(at)));
            // As if it had begun half a piece earlier: what comes out first is the sound's beginning.
            self.last = Some(0);
            self.pieces = 1;
            return;
        };
        let goes_on = last + half;
        let from = self.best(goes_on);
        out.extend(
            self.rise
                .iter()
                .enumerate()
                .map(|(at, rise)| self.at(goes_on + at) * (1.0 - rise) + self.at(from + at) * rise),
        );
        self.last = Some(from);
        self.pieces += 1;
    }

    fn at(&self, sample: usize) -> f32 {
        sample.checked_sub(self.begins).and_then(|at| self.sound.get(at)).copied().unwrap_or(0.0)
    }

    /// Near the place where it is due, where the sound is most like what comes after the last piece.
    fn best(&self, goes_on: usize) -> usize {
        let due = self.due();
        if (self.factor - 1.0).abs() < f64::EPSILON {
            return due;
        }
        let first = due.saturating_sub(self.reach).max(self.begins);
        let last = due + self.reach;
        let coarse = (first..=last).step_by(COARSE);
        let near = coarse.map(|from| (self.likeness(goes_on, from, COARSE), from));
        let near = near.max_by(|one, other| one.0.total_cmp(&other.0)).map_or(due, |(_, from)| from);
        let fine = near.saturating_sub(COARSE - 1).max(first)..=(near + COARSE - 1).min(last);
        fine.map(|from| (self.likeness(goes_on, from, 1), from))
            .max_by(|one, other| one.0.total_cmp(&other.0))
            .map_or(near, |(_, from)| from)
    }

    /// From -1 to 1, whatever the loudness: over a piece that begins at the one and at the other.
    fn likeness(&self, one: usize, other: usize, step: usize) -> f32 {
        let (mut both, mut ones, mut others) = (0.0, 0.0, 0.0);
        for at in (0..2 * self.half).step_by(step) {
            let (one, other) = (self.at(one + at), self.at(other + at));
            both += one * other;
            ones += one * one;
            others += other * other;
        }
        both / (ones * others).sqrt().max(1e-9)
    }

    fn forget(&mut self) {
        let needed = self.last.unwrap_or(0).min(self.due().saturating_sub(self.reach));
        // Not at every turn: moving what is left has its price too.
        if needed > self.begins + 8 * self.half {
            self.sound.drain(..needed - self.begins);
            self.begins = needed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 24_000;

    fn tone(hz: f32, ms: usize) -> Vec<f32> {
        let angle = |n: usize| 2.0 * std::f32::consts::PI * hz * n as f32 / RATE as f32;
        (0..RATE as usize * ms / 1000).map(|n| 0.5 * angle(n).sin()).collect()
    }

    fn stretched(sound: &[f32], factor: f64) -> Vec<f32> {
        let mut stretch = Stretch::new(factor, RATE);
        let mut out = stretch.add(sound);
        out.extend(stretch.finish());
        out
    }

    /// How often it goes from below nothing to above.
    fn waves(sound: &[f32]) -> usize {
        sound.windows(2).filter(|two| two[0] < 0.0 && two[1] >= 0.0).count()
    }

    #[test]
    fn it_takes_as_much_less_time_as_it_is_faster_and_keeps_its_pitch() {
        for hz in [70.0, 140.0, 233.0] {
            let sound = tone(hz, 1000);
            for factor in [0.8, 1.2, 1.5, 1.75, 2.0] {
                let faster = stretched(&sound, factor);
                assert_eq!(faster.len(), (sound.len() as f64 / factor).round() as usize);
                let expected = f64::from(hz) / factor;
                let waves = waves(&faster) as f64;
                assert!(
                    (waves - expected).abs() <= 1.5,
                    "{hz} Hz at {factor}: {waves} waves and not {expected}"
                );
                let middle = &faster[1000..faster.len() - 1500];
                assert!(middle.windows(2).all(|two| (two[0] - two[1]).abs() < 0.05), "it clicks at {factor}");
                let loudest = middle.iter().fold(0.0_f32, |most, sample| most.max(sample.abs()));
                assert!((0.45..0.55).contains(&loudest), "{hz} Hz at {factor}: {loudest}");
            }
        }
    }

    #[test]
    fn what_is_given_bit_by_bit_comes_to_the_same() {
        let sound: Vec<f32> =
            tone(110.0, 700).iter().zip(tone(173.0, 700)).map(|(one, other)| one + other / 2.0).collect();
        let whole = stretched(&sound, 1.5);
        for bit in [1, 500, 7680] {
            let mut stretch = Stretch::new(1.5, RATE);
            let mut out: Vec<f32> = sound.chunks(bit).flat_map(|bit| stretch.add(bit)).collect();
            out.extend(stretch.finish());
            assert!(out == whole, "in bits of {bit}");
        }
    }

    #[test]
    fn a_word_is_where_it_should_be() {
        // Silence, a tone, silence.
        let mut sound = vec![0.0; 12_000];
        sound.extend(tone(200.0, 300));
        sound.extend(vec![0.0; 12_000]);
        for factor in [0.8, 1.5, 2.0] {
            let out = stretched(&sound, factor);
            let begins = out.iter().position(|sample| sample.abs() > 0.05).unwrap() as f64;
            let off_ms = (begins - 12_000.0 / factor).abs() / 24.0;
            assert!(off_ms < 13.0, "{off_ms} ms at {factor}");
        }
    }

    #[test]
    fn at_normal_speed_nothing_changes_and_nothing_comes_of_nothing() {
        let sound = tone(200.0, 333);
        let same = stretched(&sound, 1.0);
        assert_eq!(same.len(), sound.len());
        assert!(same.iter().zip(&sound).all(|(one, other)| (one - other).abs() < 1e-6));
        assert!(stretched(&[], 2.0).is_empty());
        assert_eq!(stretched(&[0.5; 10], 2.0).len(), 5);
    }
}
