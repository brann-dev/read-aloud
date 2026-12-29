//! How loud speech sounds, so that every voice can be given the same loudness.
//!
//! The measure is the one broadcasters go by (ITU-R BS.1770): the sound is filtered
//! roughly as an ear hears it, its power is taken in blocks of 0.4 s, and blocks that are
//! much quieter than the rest are left out. A voice that pauses more is then not taken for a
//! quieter one, which it would be by the average of everything.

use std::f64::consts::PI;

const BLOCK_S: f64 = 0.4;
/// A new block begins every quarter of a block.
const STEPS_IN_BLOCK: usize = 4;
/// Quieter than this is silence, whatever the rest is.
const SILENCE_DB: f64 = -70.0;
/// So much under the average of what is not silence is a pause.
const PAUSE_DB: f64 = 10.0;

/// In decibels under full scale (LUFS). `None` when there is no sound in it, or less than
/// 0.4 s of it.
pub fn loudness(samples: &[f32], sample_rate: u32) -> Option<f64> {
    let rate = f64::from(sample_rate);
    let step = (rate * BLOCK_S) as usize / STEPS_IN_BLOCK;
    if step == 0 {
        return None;
    }
    let mut shelf = Filter::shelf(rate);
    let mut high_pass = Filter::high_pass(rate);
    let heard: Vec<f64> =
        samples.iter().map(|&sample| high_pass.next(shelf.next(f64::from(sample)))).collect();
    let steps: Vec<f64> = (heard.chunks_exact(step))
        .map(|step| step.iter().map(|sample| sample * sample).sum::<f64>() / step.len() as f64)
        .collect();
    let blocks: Vec<f64> = steps.windows(STEPS_IN_BLOCK).filter_map(mean).collect();

    let above = |least: f64| {
        mean(&blocks.iter().copied().filter(|&power| decibels(power) > least).collect::<Vec<_>>())
    };
    let sounding = decibels(above(SILENCE_DB)?);
    above(SILENCE_DB.max(sounding - PAUSE_DB)).map(decibels)
}

/// The largest sample, whichever way it points.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn mean(powers: &[f64]) -> Option<f64> {
    (!powers.is_empty()).then(|| powers.iter().sum::<f64>() / powers.len() as f64)
}

/// The loudness of a mean power. The constant is the standard's own: it makes up for what
/// the filters add at 1 kHz.
fn decibels(power: f64) -> f64 {
    -0.691 + 10.0 * power.log10()
}

/// One of the standard's two filters. It gives them for 48,000 samples a second; from the
/// frequencies behind them they are worked out here for any rate.
struct Filter {
    /// What the sound itself, and the two samples before it, count for.
    b: [f64; 3],
    /// What the two results before count for.
    a: [f64; 2],
    before: [f64; 2],
}

impl Filter {
    /// Lifts what is above about 1.7 kHz by 4 dB, as a head in front of a loudspeaker does.
    fn shelf(rate: f64) -> Self {
        let k = (PI * 1_681.974_450_955_533 / rate).tan();
        let q = 0.707_175_236_955_419_6;
        let high = 10_f64.powf(3.999_843_853_973_347 / 20.0);
        let middle = high.powf(0.499_666_774_154_541_6);
        let whole = 1.0 + k / q + k * k;
        Self {
            b: [
                (high + middle * k / q + k * k) / whole,
                2.0 * (k * k - high) / whole,
                (high - middle * k / q + k * k) / whole,
            ],
            a: [2.0 * (k * k - 1.0) / whole, (1.0 - k / q + k * k) / whole],
            before: [0.0; 2],
        }
    }

    /// Takes away what is under about 40 Hz.
    fn high_pass(rate: f64) -> Self {
        let k = (PI * 38.135_470_876_024_44 / rate).tan();
        let q = 0.500_327_037_323_877_3;
        let whole = 1.0 + k / q + k * k;
        Self {
            b: [1.0, -2.0, 1.0],
            a: [2.0 * (k * k - 1.0) / whole, (1.0 - k / q + k * k) / whole],
            before: [0.0; 2],
        }
    }

    fn next(&mut self, sample: f64) -> f64 {
        let result = self.b[0] * sample + self.before[0];
        self.before[0] = self.b[1] * sample - self.a[0] * result + self.before[1];
        self.before[1] = self.b[2] * sample - self.a[1] * result;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain tone.
    fn tone(hertz: f64, loudest: f64, seconds: f64, rate: u32) -> Vec<f32> {
        let count = (seconds * f64::from(rate)) as usize;
        (0..count).map(|n| (loudest * (2.0 * PI * hertz * n as f64 / f64::from(rate)).sin()) as f32).collect()
    }

    fn close(measured: Option<f64>, expected: f64) {
        let measured = measured.expect("there is sound in it");
        assert!((measured - expected).abs() < 0.1, "{measured} and not {expected}");
    }

    #[test]
    fn the_tone_the_standard_names_measures_what_the_standard_says() {
        // 997 Hz at full scale in one channel is -3.01, whatever the sample rate.
        for rate in [24_000, 44_100, 48_000] {
            close(loudness(&tone(997.0, 1.0, 5.0, rate), rate), -3.01);
        }
    }

    #[test]
    fn half_as_large_is_six_decibels_quieter() {
        close(loudness(&tone(997.0, 0.5, 5.0, 24_000), 24_000), -9.03);
    }

    #[test]
    fn pauses_do_not_count() {
        let mut sound = tone(997.0, 0.5, 5.0, 24_000);
        sound.extend(vec![0.0; 24_000 * 20]);
        sound.extend(tone(997.0, 0.01, 5.0, 24_000));
        // A little less than without them: two blocks are half tone and half silence.
        close(loudness(&sound, 24_000), -9.06);
    }

    #[test]
    fn a_low_hum_counts_for_less_than_a_voice() {
        let hum = loudness(&tone(30.0, 0.5, 5.0, 24_000), 24_000).unwrap();
        let high = loudness(&tone(3000.0, 0.5, 5.0, 24_000), 24_000).unwrap();
        assert!(hum < -12.0 && high > -7.0, "{hum} and {high}");
    }

    #[test]
    fn silence_and_a_blink_of_sound_have_none() {
        assert_eq!(loudness(&[], 24_000), None);
        assert_eq!(loudness(&[0.0; 48_000], 24_000), None);
        assert_eq!(loudness(&tone(997.0, 1.0, 0.3, 24_000), 24_000), None);
        assert_eq!(loudness(&[0.5; 100], 0), None);
    }

    #[test]
    fn the_peak_is_the_largest_either_way() {
        assert_eq!(peak(&[0.1, -0.7, 0.3]), 0.7);
        assert_eq!(peak(&[]), 0.0);
    }
}
