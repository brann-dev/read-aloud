//! From the rate that an engine speaks at to the one that the app plays, a stretch at a time.
//!
//! Ming makes 44,100 samples a second and the app plays 24,000. What lies over half of the lower
//! rate has to be taken out first, or it comes back as a whistle: each new sample is a weighted
//! sum of the old ones around its place, by the usual windowed sinc.

/// Old samples on either side of a new one, at the lower of the two rates.
const REACH: f64 = 24.0;
/// How much of the lower rate's half is kept: 11,040 Hz of 12,000.
const KEPT: f64 = 0.92;

/// Turns one stretch after another into the new rate, as if they had been one.
pub struct Resampler {
    /// New samples come at every `down`th of the places that lie `up` to an old sample.
    up: usize,
    down: usize,
    /// Old samples on either side of a new one.
    half: usize,
    /// For each of the `up` places between two old samples, the weights of the `2 * half` around it.
    weights: Vec<f32>,
    /// Old samples that are still needed. The first `half` of the very first ones are silence.
    old: Vec<f32>,
    /// Where the next new sample lies: after so many of `old`, and so many `up`ths more.
    at: usize,
    between: usize,
    /// So many old samples have come in, and so many new ones have gone out.
    taken: u64,
    given: u64,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let shared = gcd(from.max(1), to.max(1));
        let (up, down) = ((to.max(1) / shared) as usize, (from.max(1) / shared) as usize);
        // Going down, the sinc is as wide in old samples as there are more of these.
        let scale = (up as f64 / down as f64).min(1.0);
        let half = if up == down { 1 } else { (REACH / scale).ceil() as usize };
        let mut weights = Vec::with_capacity(up * 2 * half);
        for between in 0..up {
            let place = between as f64 / up as f64;
            let row: Vec<f64> = (0..2 * half)
                .map(|n| {
                    let away = n as f64 - (half as f64 - 1.0) - place;
                    if up == down {
                        f64::from(u8::from(away == 0.0))
                    } else {
                        weight(away, scale, half as f64)
                    }
                })
                .collect();
            // Every row adds up to one, so that nothing gets louder or quieter in a rhythm.
            let sum: f64 = row.iter().sum();
            weights.extend(row.iter().map(|weight| (weight / sum) as f32));
        }
        Self { up, down, half, weights, old: vec![0.0; half - 1], at: 0, between: 0, taken: 0, given: 0 }
    }

    /// Takes the next stretch and gives what can be said for certain by now, which is a
    /// millisecond less.
    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.taken += samples.len() as u64;
        self.old.extend_from_slice(samples);
        self.new_samples(u64::MAX)
    }

    /// Gives the rest. All together there are then as many as the old ones ask for, rounded up.
    pub fn finish(mut self) -> Vec<f32> {
        let all = (self.taken * self.up as u64).div_ceil(self.down as u64);
        self.old.extend(std::iter::repeat_n(0.0, 2 * self.half));
        self.new_samples(all)
    }

    fn new_samples(&mut self, all: u64) -> Vec<f32> {
        let width = 2 * self.half;
        let mut new = Vec::new();
        while self.given < all && self.at + width <= self.old.len() {
            let weights = &self.weights[self.between * width..][..width];
            let around = &self.old[self.at..][..width];
            new.push(weights.iter().zip(around).map(|(weight, sample)| weight * sample).sum());
            self.given += 1;
            self.between += self.down;
            self.at += self.between / self.up;
            self.between %= self.up;
        }
        let past = self.at.min(self.old.len());
        self.old.drain(..past);
        self.at -= past;
        new
    }
}

/// The sinc under a Blackman window: what is beyond the edge is 70 dB down.
fn weight(away: f64, scale: f64, half: f64) -> f64 {
    use std::f64::consts::PI;
    if away.abs() >= half {
        return 0.0;
    }
    let turn = PI * away * scale * KEPT;
    let sinc = if turn.abs() < 1e-9 { 1.0 } else { turn.sin() / turn };
    let along = PI * away / half;
    sinc * (0.42 + 0.5 * along.cos() + 0.08 * (2.0 * along).cos())
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f64, rate: u32, samples: usize) -> Vec<f32> {
        let turn = 2.0 * std::f64::consts::PI * hertz / f64::from(rate);
        (0..samples).map(|n| (0.5 * (turn * n as f64).sin()) as f32).collect()
    }

    fn whole(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
        let mut resampler = Resampler::new(from, to);
        let mut new = resampler.push(samples);
        new.extend(resampler.finish());
        new
    }

    /// The loudest of what is not near an end, where the silence around it counts in.
    fn loudest(samples: &[f32]) -> f32 {
        samples[200..samples.len() - 200].iter().fold(0.0, |most, sample| most.max(sample.abs()))
    }

    #[test]
    fn a_tone_keeps_its_pitch_its_loudness_and_its_place() {
        for (hertz, near) in [(200.0, 0.002), (3000.0, 0.002), (9000.0, 0.005)] {
            let new = whole(&tone(hertz, 44_100, 44_100), 44_100, 24_000);
            let wanted = tone(hertz, 24_000, 24_000);
            assert_eq!(new.len(), wanted.len());
            for (n, (new, wanted)) in new.iter().zip(&wanted).enumerate().skip(200).take(23_600) {
                assert!((new - wanted).abs() < near, "{hertz} Hz, sample {n}: {new} and not {wanted}");
            }
        }
    }

    #[test]
    fn what_the_new_rate_cannot_hold_is_gone_and_is_no_whistle() {
        for hertz in [13_000.0, 16_000.0, 21_000.0] {
            let new = whole(&tone(hertz, 44_100, 44_100), 44_100, 24_000);
            assert!(loudest(&new) < 0.0005, "{hertz} Hz leaves {}", loudest(&new));
        }
    }

    #[test]
    fn stretches_of_any_length_give_what_the_whole_gives() {
        let sound = tone(440.0, 44_100, 20_000);
        let wanted = whole(&sound, 44_100, 24_000);
        for length in [1, 7, 441, 4096, 13_230] {
            let mut resampler = Resampler::new(44_100, 24_000);
            let mut new = Vec::new();
            for stretch in sound.chunks(length) {
                new.extend(resampler.push(stretch));
            }
            new.extend(resampler.finish());
            assert_eq!(new, wanted, "in stretches of {length}");
        }
    }

    #[test]
    fn at_the_same_rate_nothing_changes() {
        let sound = tone(440.0, 24_000, 1000);
        assert_eq!(whole(&sound, 24_000, 24_000), sound);
        assert!(whole(&[], 24_000, 24_000).is_empty());
        assert!(whole(&[], 44_100, 24_000).is_empty());
    }

    #[test]
    fn it_goes_up_as_well() {
        let new = whole(&tone(1000.0, 16_000, 16_000), 16_000, 24_000);
        let wanted = tone(1000.0, 24_000, 24_000);
        assert_eq!(new.len(), wanted.len());
        for (n, (new, wanted)) in new.iter().zip(&wanted).enumerate().skip(200).take(23_600) {
            assert!((new - wanted).abs() < 0.002, "sample {n}: {new} and not {wanted}");
        }
    }
}
