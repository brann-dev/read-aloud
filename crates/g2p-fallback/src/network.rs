//! The forward pass of BART (`BartForConditionalGeneration` in the `transformers` library),
//! one position at a time, and the greedy decoding that misaki uses.
//!
//! A "state" is the vector of `d_model` numbers the network holds for one position. Matrices
//! are flat, row by row. Every length here comes from the config, and `Weights::tensor`
//! has checked each matrix against it.

use crate::LoadError;
use crate::config::{Config, END, MAX_LENGTH, START};
use crate::weights::Weights;

pub struct Network {
    /// One row per token. Also the output layer: a token's score is its row times the state.
    tokens: Vec<f32>,
    score_bias: Vec<f32>,
    width: usize,
    encoder_input: Input,
    encoder: Vec<EncoderLayer>,
    decoder_input: Input,
    decoder: Vec<DecoderLayer>,
}

impl Network {
    pub fn load(config: &Config, weights: &Weights) -> Result<Self, LoadError> {
        let width = config.d_model;
        Ok(Self {
            tokens: weights.tensor("model.shared.weight", &[config.vocab_size, width])?,
            score_bias: weights.tensor("final_logits_bias", &[1, config.vocab_size])?,
            width,
            encoder_input: Input::load(config, weights, "model.encoder")?,
            encoder: (0..config.encoder_layers)
                .map(|n| EncoderLayer::load(config, weights, &format!("model.encoder.layers.{n}")))
                .collect::<Result<_, _>>()?,
            decoder_input: Input::load(config, weights, "model.decoder")?,
            decoder: (0..config.decoder_layers)
                .map(|n| DecoderLayer::load(config, weights, &format!("model.decoder.layers.{n}")))
                .collect::<Result<_, _>>()?,
        })
    }

    /// The answer to a word, both as tokens: at each step the token with the highest score,
    /// until that is the end mark or the answer is as long as it may get.
    ///
    /// `word` must fit the model's positions, and its tokens must be in the vocabulary.
    pub fn generate(&self, word: &[usize]) -> Vec<usize> {
        let word = self.encode(word);
        let mut layers: Vec<_> = (self.decoder.iter())
            .map(|layer| (layer, Memory::default(), layer.word_attention.remember(&word)))
            .collect();

        let mut answer = Vec::new();
        let mut token = START;
        // The start mark and the forced end mark take two of the places.
        for position in 0..MAX_LENGTH - 2 {
            let mut state = self.decoder_input.state(self.row(token), position);
            for (layer, answer_so_far, word) in &mut layers {
                layer.apply(&mut state, answer_so_far, word);
            }
            token = self.best_token(&state);
            if token == END {
                break;
            }
            answer.push(token);
        }
        answer
    }

    fn encode(&self, word: &[usize]) -> Vec<Vec<f32>> {
        let mut states: Vec<_> = (word.iter().enumerate())
            .map(|(position, &token)| self.encoder_input.state(self.row(token), position))
            .collect();
        for layer in &self.encoder {
            layer.apply(&mut states);
        }
        states
    }

    fn row(&self, token: usize) -> &[f32] {
        &self.tokens[token * self.width..][..self.width]
    }

    fn best_token(&self, state: &[f32]) -> usize {
        let mut best = (0, f32::NEG_INFINITY);
        for (token, bias) in self.score_bias.iter().enumerate() {
            let score = dot(self.row(token), state) + bias;
            if score > best.1 {
                best = (token, score);
            }
        }
        best.0
    }
}

/// Turns a token's row and its position into the first state.
struct Input {
    positions: Vec<f32>,
    norm: LayerNorm,
}

impl Input {
    /// BART leaves the first two rows of its position table unused.
    const UNUSED_ROWS: usize = 2;

    fn load(config: &Config, weights: &Weights, name: &str) -> Result<Self, LoadError> {
        let rows = config.max_position_embeddings + Self::UNUSED_ROWS;
        Ok(Self {
            positions: weights.tensor(&format!("{name}.embed_positions.weight"), &[rows, config.d_model])?,
            norm: LayerNorm::load(config, weights, &format!("{name}.layernorm_embedding"))?,
        })
    }

    fn state(&self, token: &[f32], position: usize) -> Vec<f32> {
        let mut state = token.to_vec();
        add(&mut state, &self.positions[(position + Self::UNUSED_ROWS) * token.len()..][..token.len()]);
        self.norm.apply(&mut state);
        state
    }
}

struct EncoderLayer {
    attention: Attention,
    attention_norm: LayerNorm,
    feed_forward: FeedForward,
}

impl EncoderLayer {
    fn load(config: &Config, weights: &Weights, name: &str) -> Result<Self, LoadError> {
        let heads = config.encoder_attention_heads;
        Ok(Self {
            attention: Attention::load(config, heads, weights, &format!("{name}.self_attn"))?,
            attention_norm: LayerNorm::load(config, weights, &format!("{name}.self_attn_layer_norm"))?,
            feed_forward: FeedForward::load(config, config.encoder_ffn_dim, weights, name)?,
        })
    }

    fn apply(&self, states: &mut [Vec<f32>]) {
        let memory = self.attention.remember(states);
        for state in states {
            self.attention.apply(state, &memory);
            self.attention_norm.apply(state);
            self.feed_forward.apply(state);
        }
    }
}

struct DecoderLayer {
    answer_attention: Attention,
    answer_attention_norm: LayerNorm,
    word_attention: Attention,
    word_attention_norm: LayerNorm,
    feed_forward: FeedForward,
}

impl DecoderLayer {
    fn load(config: &Config, weights: &Weights, name: &str) -> Result<Self, LoadError> {
        let attention = |part: &str| {
            let heads = config.decoder_attention_heads;
            Attention::load(config, heads, weights, &format!("{name}.{part}"))
        };
        let norm = |part: &str| LayerNorm::load(config, weights, &format!("{name}.{part}"));
        Ok(Self {
            answer_attention: attention("self_attn")?,
            answer_attention_norm: norm("self_attn_layer_norm")?,
            word_attention: attention("encoder_attn")?,
            word_attention_norm: norm("encoder_attn_layer_norm")?,
            feed_forward: FeedForward::load(config, config.decoder_ffn_dim, weights, name)?,
        })
    }

    /// Takes the newest position through the layer and adds it to `answer`, which holds the
    /// positions before it: a position never sees a later one.
    fn apply(&self, state: &mut [f32], answer: &mut Memory, word: &Memory) {
        self.answer_attention.remember_one(state, answer);
        self.answer_attention.apply(state, answer);
        self.answer_attention_norm.apply(state);
        self.word_attention.apply(state, word);
        self.word_attention_norm.apply(state);
        self.feed_forward.apply(state);
    }
}

/// Multi-head attention.
struct Attention {
    query: Linear,
    key: Linear,
    value: Linear,
    output: Linear,
    heads: usize,
}

/// What an attention can look back at: a key and a value for each position, end to end.
#[derive(Default)]
struct Memory {
    keys: Vec<f32>,
    values: Vec<f32>,
}

impl Attention {
    fn load(config: &Config, heads: usize, weights: &Weights, name: &str) -> Result<Self, LoadError> {
        let width = config.d_model;
        let linear = |part: &str| Linear::load(weights, &format!("{name}.{part}"), width, width);
        Ok(Self {
            query: linear("q_proj")?,
            key: linear("k_proj")?,
            value: linear("v_proj")?,
            output: linear("out_proj")?,
            heads,
        })
    }

    fn remember(&self, states: &[Vec<f32>]) -> Memory {
        let mut memory = Memory::default();
        for state in states {
            self.remember_one(state, &mut memory);
        }
        memory
    }

    fn remember_one(&self, state: &[f32], memory: &mut Memory) {
        memory.keys.extend(self.key.apply(state));
        memory.values.extend(self.value.apply(state));
    }

    /// Adds to the state what it finds in the memory.
    fn apply(&self, state: &mut [f32], memory: &Memory) {
        let width = state.len();
        let head_width = width / self.heads;
        let scale = (head_width as f32).sqrt().recip();
        let query = self.query.apply(state);
        let mut found = vec![0.0; width];
        for start in (0..width).step_by(head_width) {
            let head = start..start + head_width;
            let mut shares: Vec<f32> = (memory.keys.chunks_exact(width))
                .map(|key| dot(&query[head.clone()], &key[head.clone()]) * scale)
                .collect();
            softmax(&mut shares);
            for (share, value) in shares.iter().zip(memory.values.chunks_exact(width)) {
                for (sum, number) in found[head.clone()].iter_mut().zip(&value[head.clone()]) {
                    *sum += share * number;
                }
            }
        }
        add(state, &self.output.apply(&found));
    }
}

/// Two linear steps with a GELU between them, added to the state and normalised.
struct FeedForward {
    widen: Linear,
    narrow: Linear,
    norm: LayerNorm,
}

impl FeedForward {
    fn load(config: &Config, inner_width: usize, weights: &Weights, layer: &str) -> Result<Self, LoadError> {
        let width = config.d_model;
        Ok(Self {
            widen: Linear::load(weights, &format!("{layer}.fc1"), width, inner_width)?,
            narrow: Linear::load(weights, &format!("{layer}.fc2"), inner_width, width)?,
            norm: LayerNorm::load(config, weights, &format!("{layer}.final_layer_norm"))?,
        })
    }

    fn apply(&self, state: &mut [f32]) {
        let mut inner = self.widen.apply(state);
        for number in &mut inner {
            *number = gelu(*number);
        }
        add(state, &self.narrow.apply(&inner));
        self.norm.apply(state);
    }
}

struct Linear {
    weight: Vec<f32>,
    bias: Vec<f32>,
    inputs: usize,
}

impl Linear {
    fn load(weights: &Weights, name: &str, inputs: usize, outputs: usize) -> Result<Self, LoadError> {
        Ok(Self {
            weight: weights.tensor(&format!("{name}.weight"), &[outputs, inputs])?,
            bias: weights.tensor(&format!("{name}.bias"), &[outputs])?,
            inputs,
        })
    }

    fn apply(&self, input: &[f32]) -> Vec<f32> {
        (self.weight.chunks_exact(self.inputs).zip(&self.bias))
            .map(|(row, bias)| dot(row, input) + bias)
            .collect()
    }
}

struct LayerNorm {
    weight: Vec<f32>,
    bias: Vec<f32>,
}

impl LayerNorm {
    /// PyTorch's default, which BART does not change.
    const EPSILON: f32 = 1e-5;

    fn load(config: &Config, weights: &Weights, name: &str) -> Result<Self, LoadError> {
        Ok(Self {
            weight: weights.tensor(&format!("{name}.weight"), &[config.d_model])?,
            bias: weights.tensor(&format!("{name}.bias"), &[config.d_model])?,
        })
    }

    fn apply(&self, state: &mut [f32]) {
        let count = state.len() as f32;
        let mean = state.iter().sum::<f32>() / count;
        let variance = state.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / count;
        let scale = (variance + Self::EPSILON).sqrt().recip();
        for ((x, weight), bias) in state.iter_mut().zip(&self.weight).zip(&self.bias) {
            *x = (*x - mean) * scale * weight + bias;
        }
    }
}

fn add(state: &mut [f32], change: &[f32]) {
    for (x, y) in state.iter_mut().zip(change) {
        *x += y;
    }
}

/// Nearly all of the work is here. The sums run side by side so that the compiler can use
/// the processor's vector instructions, which it may not do for one running sum.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    const LANES: usize = 16;
    let (a_chunks, a_rest) = a.as_chunks::<LANES>();
    let (b_chunks, b_rest) = b.as_chunks::<LANES>();
    let mut sums = [0.0f32; LANES];
    for (a, b) in a_chunks.iter().zip(b_chunks) {
        for lane in 0..LANES {
            sums[lane] += a[lane] * b[lane];
        }
    }
    let rest: f32 = a_rest.iter().zip(b_rest).map(|(a, b)| a * b).sum();
    sums.iter().sum::<f32>() + rest
}

fn softmax(numbers: &mut [f32]) {
    let highest = numbers.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for number in &mut *numbers {
        *number = (*number - highest).exp();
    }
    let sum: f32 = numbers.iter().sum();
    for number in numbers {
        *number /= sum;
    }
}

/// The exact GELU, `x * Φ(x)`, which is what "gelu" means in the model's config; the tanh
/// version is another function.
fn gelu(x: f32) -> f32 {
    let x = f64::from(x);
    (x * 0.5 * (1.0 + erf(x * std::f64::consts::FRAC_1_SQRT_2))) as f32
}

/// The error function, which stable Rust does not have: Abramowitz and Stegun, Handbook of
/// Mathematical Functions, formula 7.1.26. It is off by at most 1.5e-7, about the precision
/// of an `f32`.
fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let sum =
        t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    (1.0 - sum * (-x * x).exp()).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erf_is_right_to_its_stated_error() {
        // From Python's math.erf.
        for (x, expected) in [
            (0.0, 0.0),
            (0.1, 0.1124629160182849),
            (0.5, 0.5204998778130465),
            (1.0, 0.8427007929497149),
            (2.0, 0.9953222650189527),
            (4.0, 0.9999999845827421),
        ] {
            assert!((erf(x) - expected).abs() <= 1.5e-7, "erf({x})");
            assert!((erf(-x) + expected).abs() <= 1.5e-7, "erf(-{x})");
        }
    }

    #[test]
    fn dot_counts_every_number_once() {
        for length in [0, 1, 15, 16, 17, 128, 130] {
            let numbers: Vec<f32> = (1..=length).map(|n| n as f32).collect();
            let ones = vec![1.0; length];
            assert_eq!(dot(&numbers, &ones), (length * (length + 1) / 2) as f32);
        }
    }

    #[test]
    fn softmax_adds_up_to_one_and_does_not_overflow() {
        let mut numbers = [1000.0, 1000.0, -1000.0];
        softmax(&mut numbers);
        assert_eq!(numbers, [0.5, 0.5, 0.0]);
    }
}
