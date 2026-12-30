//! How much of each pitch is in a short piece of sound.

use std::f32::consts::PI;

/// The Fourier transform of so many samples, a power of two.
pub(crate) struct Fourier {
    /// Where each sample goes before the first round.
    order: Vec<usize>,
    /// The cosine and sine of each of the first half of the steps around the circle.
    turns: Vec<(f32, f32)>,
}

impl Fourier {
    pub(crate) fn new(length: usize) -> Self {
        assert!(length.is_power_of_two() && length >= 2, "{length} is no power of two");
        let bits = length.trailing_zeros();
        let order = (0..length).map(|at| at.reverse_bits() >> (usize::BITS - bits)).collect();
        let turn = |at: usize| {
            let angle = -2.0 * PI * at as f32 / length as f32;
            (angle.cos(), angle.sin())
        };
        Self { order, turns: (0..length / 2).map(turn).collect() }
    }

    /// The strength of each pitch from none to half as many as there are samples, squared. Missing
    /// samples count as silence.
    pub(crate) fn power(&self, samples: &[f32], out: &mut Vec<f32>) {
        let length = self.order.len();
        let mut values: Vec<(f32, f32)> =
            self.order.iter().map(|&from| (samples.get(from).copied().unwrap_or(0.0), 0.0)).collect();
        let mut half = 1;
        while half < length {
            let every = length / (2 * half);
            for block in values.chunks_exact_mut(2 * half) {
                let (low, high) = block.split_at_mut(half);
                for (at, (one, other)) in low.iter_mut().zip(high).enumerate() {
                    let (cos, sin) = self.turns[at * every];
                    let turned = (other.0 * cos - other.1 * sin, other.0 * sin + other.1 * cos);
                    *other = (one.0 - turned.0, one.1 - turned.1);
                    *one = (one.0 + turned.0, one.1 + turned.1);
                }
            }
            half *= 2;
        }
        out.clear();
        out.extend(values[..=length / 2].iter().map(|(real, imaginary)| real * real + imaginary * imaginary));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_what_the_long_way_gives() {
        let samples: Vec<f32> = (0..64).map(|n| ((n * n * 7) % 31) as f32 / 31.0 - 0.4).collect();
        let mut quick = Vec::new();
        Fourier::new(64).power(&samples[..60], &mut quick);
        assert_eq!(quick.len(), 33);
        for (pitch, quick) in quick.iter().enumerate() {
            let (mut real, mut imaginary) = (0.0, 0.0);
            for (n, sample) in samples[..60].iter().enumerate() {
                let angle = -2.0 * std::f64::consts::PI * (n * pitch) as f64 / 64.0;
                real += f64::from(*sample) * angle.cos();
                imaginary += f64::from(*sample) * angle.sin();
            }
            let slow = real * real + imaginary * imaginary;
            assert!((f64::from(*quick) - slow).abs() < 1e-3, "{pitch}: {quick} and not {slow}");
        }
    }
}
