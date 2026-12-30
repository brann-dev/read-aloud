//! The network that tells the sounds of English apart: five layers of convolutions, 75 thousand
//! numbers. It looks at a third of a second on either side of each step.

use crate::spectrum::{BANDS, Bands};

/// What the network can tell apart, after "nothing is said": in this order, which is that of its
/// last layer.
const SOUNDS: &str = "AIOWYQaiuɑɔəɛɜɪʊʌæᵊᵻɐɒbdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθTʔ";
/// Nothing is said.
pub(crate) const PAUSE: u8 = 0;
/// Something is said, and there is no telling what.
const ANYTHING: u8 = u8::MAX;
/// What it is worth less that something fits which is not known.
const NOT_KNOWN: f32 = 1.0;

const WIDTH: usize = 96;
const FIRST_REACH: usize = 5;
const REACH: usize = 7;
/// How many steps apart the values are that each layer looks at.
const APART: [usize; 5] = [1, 1, 2, 2, 3];

/// 16-bit floats, in the order in which `built_in` reads them.
const WEIGHTS: &[u8] = include_bytes!("../data/weights.bin");

/// How well each sound fits at each step. More is better.
#[derive(Debug)]
pub(crate) struct Fits {
    classes: usize,
    values: Vec<f32>,
}

impl Fits {
    pub(crate) fn len(&self) -> usize {
        self.values.len() / self.classes
    }

    pub(crate) fn of(&self, step: usize, sound: u8) -> f32 {
        let row = &self.values[step * self.classes..(step + 1) * self.classes];
        if sound == ANYTHING {
            return row[1..].iter().copied().fold(f32::MIN, f32::max) - NOT_KNOWN;
        }
        row[usize::from(sound)]
    }

    #[cfg(test)]
    pub(crate) fn from_rows(rows: Vec<Vec<f32>>) -> Self {
        Self { classes: rows[0].len(), values: rows.concat() }
    }
}

/// A layer that mixes the values of a step.
#[derive(Debug)]
struct Mix {
    /// A row for each value that comes out.
    weights: Vec<f32>,
    bias: Vec<f32>,
}

#[derive(Debug)]
struct Layer {
    /// For each value a few weights over the steps around it.
    along: Vec<f32>,
    along_bias: Vec<f32>,
    mix: Mix,
}

#[derive(Debug)]
pub(crate) struct Network {
    /// The bands of five steps in a row, one step's after the other's.
    first: Mix,
    layers: Vec<Layer>,
    last: Mix,
    /// How common each sound is, which is taken off: that one is rare is no reason against it where
    /// the words say that it is there.
    common: Vec<f32>,
}

impl Network {
    pub(crate) fn built_in() -> Self {
        let mut numbers = WEIGHTS.as_chunks::<2>().0.iter().map(|two| from_half(u16::from_le_bytes(*two)));
        let mut take = |count: usize| -> Vec<f32> { numbers.by_ref().take(count).collect() };
        let classes = SOUNDS.chars().count() + 1;
        let mut mix = |from: usize, to: usize| Mix { weights: take(from * to), bias: take(to) };
        let first = mix(FIRST_REACH * BANDS, WIDTH);
        let mut layers = Vec::new();
        for _ in APART {
            let along = mix(REACH, WIDTH);
            layers.push(Layer { along: along.weights, along_bias: along.bias, mix: mix(WIDTH, WIDTH) });
        }
        let last = mix(WIDTH, classes);
        Self { first, layers, last, common: take(classes) }
    }

    /// The sounds of a word as the network knows them. Marks of stress and length are no sounds.
    pub(crate) fn sounds(&self, word: &str) -> Vec<u8> {
        let row = |letter: char| SOUNDS.chars().position(|sound| sound == letter);
        let known: Vec<u8> =
            word.chars().filter_map(row).filter_map(|row| u8::try_from(row + 1).ok()).collect();
        if known.is_empty() { vec![ANYTHING] } else { known }
    }

    pub(crate) fn fits(&self, bands: &Bands) -> Fits {
        let steps = bands.len();
        let mut values = vec![0.0; steps * WIDTH];
        let mut near = [0.0; FIRST_REACH * BANDS];
        for (step, out) in values.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            for (at, near) in near.as_chunks_mut::<BANDS>().0.iter_mut().enumerate() {
                match (step + at).checked_sub(FIRST_REACH / 2).and_then(|from| bands.get(from)) {
                    Some(row) => near.copy_from_slice(row),
                    None => near.fill(0.0),
                }
            }
            self.first.apply(&near, out);
            out.iter_mut().for_each(|value| *value = value.max(0.0));
        }

        let (mut gathered, mut mixed) = ([0.0; WIDTH], [0.0; WIDTH]);
        for (layer, apart) in self.layers.iter().zip(APART) {
            let before = values.clone();
            for (step, out) in values.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
                gathered.copy_from_slice(&layer.along_bias);
                for at in 0..REACH {
                    let from =
                        (step + at * apart).checked_sub(REACH / 2 * apart).filter(|from| *from < steps);
                    let Some(from) = from else { continue };
                    let row = &before[from * WIDTH..(from + 1) * WIDTH];
                    for ((sum, value), weights) in
                        gathered.iter_mut().zip(row).zip(layer.along.as_chunks::<REACH>().0)
                    {
                        *sum += value * weights[at];
                    }
                }
                layer.mix.apply(&gathered, &mut mixed);
                for (value, more) in out.iter_mut().zip(&mixed) {
                    *value += more.max(0.0);
                }
            }
        }

        let classes = self.common.len();
        let mut fits = vec![0.0; steps * classes];
        for (values, out) in values.as_chunks::<WIDTH>().0.iter().zip(fits.chunks_exact_mut(classes)) {
            self.last.apply(values, out);
            let most = out.iter().copied().fold(f32::MIN, f32::max);
            let all = most + out.iter().map(|value| (value - most).exp()).sum::<f32>().ln();
            for (value, common) in out.iter_mut().zip(&self.common) {
                *value -= all + common;
            }
        }
        Fits { classes, values: fits }
    }
}

impl Mix {
    fn apply(&self, values: &[f32], out: &mut [f32]) {
        for ((out, weights), bias) in
            out.iter_mut().zip(self.weights.chunks_exact(values.len())).zip(&self.bias)
        {
            *out = bias + dot(weights, values);
        }
    }
}

/// Eight sums side by side, which the compiler turns into instructions that do eight at once.
fn dot(one: &[f32], other: &[f32]) -> f32 {
    let mut sums = [0.0; 8];
    let ((ones, one_rest), (others, other_rest)) = (one.as_chunks::<8>(), other.as_chunks::<8>());
    for (one, other) in ones.iter().zip(others) {
        for ((sum, one), other) in sums.iter_mut().zip(one).zip(other) {
            *sum += one * other;
        }
    }
    sums.iter().sum::<f32>() + one_rest.iter().zip(other_rest).map(|(one, other)| one * other).sum::<f32>()
}

/// A number of 16 bits: a sign, five bits of size and ten of detail.
fn from_half(bits: u16) -> f32 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let (size, detail) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023));
    let value =
        if size == 0 { detail * 2_f32.powi(-24) } else { (1.0 + detail / 1024.0) * 2_f32.powi(size - 15) };
    sign * value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_16_bits_are_read() {
        for (bits, value) in
            [(0x3c00, 1.0), (0xc000, -2.0), (0x3555, 0.333_251_95), (0x0001, 5.960_464_5e-8), (0, 0.0)]
        {
            assert_eq!(from_half(bits), value);
        }
    }

    #[test]
    fn the_weights_are_all_there_and_nothing_else() {
        let network = Network::built_in();
        let mix = |mix: &Mix| mix.weights.len() + mix.bias.len();
        let layers: usize =
            network.layers.iter().map(|it| it.along.len() + it.along_bias.len() + mix(&it.mix)).sum();
        let numbers = mix(&network.first) + layers + mix(&network.last) + network.common.len();
        assert_eq!(numbers * 2, WEIGHTS.len());
        assert_eq!(network.common.len(), SOUNDS.chars().count() + 1);
    }

    /// As the network answered where it was taught (`tools/teach.py`): the same sound, the same steps.
    #[test]
    fn it_answers_as_where_it_was_taught() {
        let mut angle = 0.0_f64;
        let sound: Vec<f32> = (0..24_000)
            .map(|n| {
                angle += 0.02 + 0.3 * (f64::from(n) / 2500.0).sin().abs();
                angle.sin() as f32 * 0.3
            })
            .collect();
        let fits = Network::built_in().fits(&crate::spectrum::of(&sound, 24_000));
        let golden: std::collections::HashMap<usize, Vec<f32>> =
            serde_json::from_str(include_str!("../tests/golden.json")).unwrap();
        assert_eq!((fits.len(), golden.len()), (101, 5));
        for (step, row) in golden {
            for (sound, expected) in row.iter().enumerate() {
                let found = fits.of(step, u8::try_from(sound).unwrap());
                assert!(
                    (found - expected).abs() < 0.05,
                    "step {step}, sound {sound}: {found} and not {expected}"
                );
            }
        }
    }

    #[test]
    fn marks_are_no_sounds() {
        let network = Network::built_in();
        assert_eq!(network.sounds("sˈiː").len(), 2);
        assert_eq!(network.sounds("t\u{2019}ˌ").len(), 1);
        assert_eq!(network.sounds("ˈ"), [ANYTHING]);
    }
}
