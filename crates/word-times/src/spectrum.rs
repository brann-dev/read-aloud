//! A recording as the network is given it: for every hundredth of a second how loud each of forty
//! bands of pitch is, from 60 to 7600 Hz, on the scale that ears hear by.

use crate::STEP_MS;
use crate::fourier::Fourier;

pub(crate) const BANDS: usize = 40;
const LOWEST_HZ: f32 = 60.0;
const HIGHEST_HZ: f32 = 7600.0;
/// Each look takes in 25 ms, with its middle at the step.
const WINDOW_MS: u32 = 25;
/// Quieter than this is silence, whatever is in it.
const SILENCE: f32 = 1e-9;
/// What is so far under the loudest is quiet, and says nothing of the voice's colour: 35 dB.
const QUIET: f32 = 8.0;

/// One row for each step.
pub(crate) type Bands = Vec<[f32; BANDS]>;

pub(crate) fn of(samples: &[f32], rate: u32) -> Bands {
    let mut bands = loudness(samples, rate);
    take_off_colour(&mut bands);
    bands
}

fn loudness(samples: &[f32], rate: u32) -> Bands {
    let window = (rate * WINDOW_MS / 1000).max(2) as usize;
    let step = (rate * STEP_MS / 1000).max(1) as usize;
    let length = window.next_power_of_two();
    let fourier = Fourier::new(length);
    let shape: Vec<f32> = (0..window)
        .map(|at| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * at as f32 / window as f32).cos())
        .collect();
    let weight = shape.iter().sum::<f32>().powi(2);
    let shares = shares(rate as f32 / length as f32, length / 2 + 1);

    let (mut piece, mut power) = (vec![0.0; window], Vec::with_capacity(length));
    (0..=samples.len() / step)
        .map(|at| {
            let begins = at * step;
            for (n, (value, shape)) in piece.iter_mut().zip(&shape).enumerate() {
                // Half of the window lies before the step.
                let sample = (begins + n).checked_sub(window / 2).and_then(|from| samples.get(from));
                *value = sample.copied().unwrap_or(0.0) * shape;
            }
            fourier.power(&piece, &mut power);
            let mut row = [0.0; BANDS];
            for (row, (first, shares)) in row.iter_mut().zip(&shares) {
                let sum: f32 = power[*first..].iter().zip(shares).map(|(power, share)| power * share).sum();
                *row = (sum / weight + SILENCE).ln();
            }
            row
        })
        .collect()
}

/// How much each pitch counts in each band: up from the middle of the band before to its own, and
/// down to that of the next. From the first pitch that counts at all.
fn shares(hz_apart: f32, pitches: usize) -> Vec<(usize, Vec<f32>)> {
    let heard = |hz: f32| 2595.0 * (1.0 + hz / 700.0).log10();
    let hz = |heard: f32| 700.0 * (10_f32.powf(heard / 2595.0) - 1.0);
    let (lowest, highest) = (heard(LOWEST_HZ), heard(HIGHEST_HZ));
    let edge = |at: usize| hz(lowest + (highest - lowest) * at as f32 / (BANDS + 1) as f32);
    (0..BANDS)
        .map(|band| {
            let (below, middle, above) = (edge(band), edge(band + 1), edge(band + 2));
            let share = |pitch: usize| {
                let hz = pitch as f32 * hz_apart;
                ((hz - below) / (middle - below)).min((above - hz) / (above - middle)).max(0.0)
            };
            let first = (0..pitches).find(|pitch| share(*pitch) > 0.0).unwrap_or(0);
            let shares = (first..pitches).map(share).take_while(|share| *share > 0.0).collect();
            (first, shares)
        })
        .collect()
}

/// Voices and the rooms they were recorded in differ in how loud each band is throughout. That is
/// taken off, going by what is not quiet.
fn take_off_colour(bands: &mut Bands) {
    let loudest = |row: &[f32; BANDS]| row.iter().copied().fold(f32::MIN, f32::max);
    let top = bands.iter().map(loudest).fold(f32::MIN, f32::max);
    let mut mean = [0.0; BANDS];
    let mut count = 0.0;
    for row in bands.iter().filter(|row| loudest(row) > top - QUIET) {
        count += 1.0;
        for (mean, value) in mean.iter_mut().zip(row) {
            *mean += value;
        }
    }
    for row in bands {
        for (value, mean) in row.iter_mut().zip(&mean) {
            *value = ((*value - mean / count) / 3.0).clamp(-4.0, 4.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, rate: u32) -> Vec<f32> {
        (0..rate).map(|n| 0.3 * (2.0 * std::f32::consts::PI * hz * n as f32 / rate as f32).sin()).collect()
    }

    fn loudest_band(samples: &[f32], rate: u32) -> usize {
        let row = loudness(samples, rate)[50];
        (0..BANDS).max_by(|one, other| row[*one].total_cmp(&row[*other])).unwrap()
    }

    #[test]
    fn a_tone_is_in_the_same_band_whatever_the_rate() {
        let bands: Vec<usize> =
            [16_000, 22_050, 24_000, 48_000].map(|rate| loudest_band(&tone(1000.0, rate), rate)).into();
        assert!(bands.iter().all(|band| *band == bands[0]), "{bands:?}");
        assert!(loudest_band(&tone(3000.0, 24_000), 24_000) > bands[0]);
    }

    #[test]
    fn there_is_a_row_for_every_hundredth_of_a_second() {
        assert_eq!(of(&tone(300.0, 24_000), 24_000).len(), 101);
        assert_eq!(of(&[0.0; 10], 24_000).len(), 1);
    }

    #[test]
    fn how_loud_the_recording_is_does_not_matter() {
        // A tone in a hiss: there is something in every band.
        let hiss = |n: usize| ((n as u32).wrapping_mul(2_654_435_761) >> 20) as f32 / 40_000.0 - 0.05;
        let mut sound = tone(500.0, 24_000);
        sound.extend(tone(2500.0, 24_000));
        sound.iter_mut().enumerate().for_each(|(n, sample)| *sample += hiss(n));
        let quieter: Vec<f32> = sound.iter().map(|sample| sample * 0.3).collect();
        for (one, other) in of(&sound, 24_000).iter().flatten().zip(of(&quieter, 24_000).iter().flatten()) {
            assert!((one - other).abs() < 0.05, "{one} and {other}");
        }
    }
}
