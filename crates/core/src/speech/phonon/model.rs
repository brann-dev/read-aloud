//! Phonon's network, a frame at a time.
//!
//! It runs in its makers' own runtime, the crate `ptts`, on the processor. Of that only the steps are
//! used and not the interface that speaks a whole text on threads of its own: here a sentence can be left
//! off between any two frames, nothing is worked out ahead of what was asked for, and it takes its turn
//! with the other engines.
//!
//! The weights are read from the file of 8-bit numbers and worked with as 32-bit ones. For that the
//! arithmetic looks at what the processor can do while it runs. For 8-bit numbers it decides that when the
//! app is compiled, and an app that is to run on every computer would get the slow way everywhere
//! (docs/results/speech-engines.md).

use std::collections::HashMap;
use std::path::Path;

use ptts::Tokenizer;
use ptts::checkpoint::read_config;
use ptts::flow_lm::{FlowLMState, NormalRng, StepInput};
use ptts::loader::{load_conditions, load_voice_emb, load_weights};
use ptts::mimi::MimiDecoderState;
use ptts::plan::{Chunk, EosPolicy, FadeIn, fit_or_error};
use ptts::tts_model::{TTSConfig, TTSModel, TTSState};
use xn::{CPU, CpuDevice, Tensor, Unquantized};

use super::tokens::Tokens;

type Numbers = Unquantized<f32, CpuDevice>;

/// How much chance there is in how a sentence is said, and which chance: always the same, so that a
/// sentence sounds the same every time. Both are what the runtime itself takes when nobody says anything.
const TEMPERATURE: f32 = 0.3;
const SEED: u64 = 4_242_424_242_424_242;
/// In pieces of words. What is longer is spoken as if it were two sentences: beyond that the network
/// begins to leave out words, by its makers' account.
const LONGEST: usize = 200;
/// So many frames are turned into sound at once, which takes less work than one by one.
const AT_ONCE: usize = 4;

pub(super) struct Model {
    network: TTSModel<Numbers>,
    config: TTSConfig,
    conditions: Option<Tensor<f32, CpuDevice>>,
    tokens: Tokens,
}

/// A voice that the network has listened to, which takes as long as a second of speech: to begin a
/// sentence from.
pub(super) struct Heard(TTSState<Numbers>);

/// A sentence that is being spoken.
pub(super) struct Sentence {
    /// What is still to be said, the next last: more than one only of a very long sentence.
    parts: Vec<Chunk>,
    part: Option<Part>,
    /// Which chance it is spoken with.
    chance: u64,
}

struct Part {
    state: TTSState<Numbers>,
    sound: MimiDecoderState<f32, CpuDevice>,
    last: Option<Tensor<f32, CpuDevice>>,
    chance: NormalRng,
    end: EosPolicy,
    /// How many frames it may have yet.
    left: usize,
    fade: FadeIn,
}

/// What came of asking for more.
pub(super) enum More {
    Sound(Vec<f32>),
    /// All of it was said.
    End,
    /// It did not come to an end in the time that the text could take at most: what it said last is
    /// no speech.
    Lost,
}

impl Tokenizer for Tokens {
    fn encode(&self, text: &str) -> xn::Result<Vec<u32>> {
        Ok(self.of(text))
    }

    /// Only asked for by what is not used here.
    fn decode(&self, _tokens: &[u32]) -> xn::Result<String> {
        Err(xn::Error::msg("the pieces are not put together again here"))
    }
}

impl Model {
    pub(super) fn open(config: &Path, tokenizer: &Path, weights: &Path) -> Result<Self, String> {
        let config = read_config(config).map_err(|error| error.to_string())?;
        let json = std::fs::read(tokenizer).map_err(|error| error.to_string())?;
        let tokens = Tokens::from_json(&json)?;
        let opened = || -> ptts::Result<_> {
            let weights = load_weights::<Numbers>(weights, &CPU)?;
            let nothing = HashMap::new();
            // Text is cut by `tokens` itself; the network only wants to have something that does it.
            let network = TTSModel::load(&weights, Box::new(NoTokens), &config, &nothing)?;
            Ok((network, load_conditions(&weights, &config, &nothing)?))
        };
        let (network, conditions) = opened().map_err(|error| error.to_string())?;
        Ok(Self { network, config, conditions, tokens })
    }

    pub(super) fn sample_rate(&self) -> u32 {
        u32::try_from(self.network.sample_rate()).unwrap_or(u32::MAX)
    }

    /// Has the network listen to a voice's file.
    pub(super) fn hear(&self, voice: &Path) -> Result<Heard, String> {
        let hear = || -> ptts::Result<_> {
            let known = self.config.embeddings_ext.as_deref();
            let voice = load_voice_emb(voice, known, self.network.speaker_proj(), &CPU)?;
            let frames = self.network.voice_prompt_len(voice.dim(1usize)?);
            let mut state = self.network.init_flow_lm_state(1, frames)?;
            state.flow_lm_state.conditions = self.conditions.clone();
            self.network.prompt_audio(&mut state, &voice)?;
            Ok(Heard(state))
        };
        hear().map_err(|error| error.to_string())
    }

    /// `text` is in words, without a figure in it. With another `chance` it is said a little otherwise.
    pub(super) fn begin(&self, text: &str, chance: u64) -> Result<Sentence, String> {
        let rate = self.config.mimi.frame_rate;
        let cut = || {
            let whole = Chunk::new(text.to_string(), &self.tokens, rate)?;
            fit_or_error(vec![whole], LONGEST, &self.tokens, rate)
        };
        let mut parts = cut().map_err(|error| error.to_string())?;
        parts.reverse();
        Ok(Sentence { parts, part: None, chance })
    }

    /// Goes on with a sentence for a third of a second of speech, or to its end.
    pub(super) fn go_on(&self, sentence: &mut Sentence, voice: &Heard) -> Result<More, String> {
        self.step(sentence, voice).map_err(|error| error.to_string())
    }

    fn step(&self, sentence: &mut Sentence, voice: &Heard) -> ptts::Result<More> {
        let mut part = match sentence.part.take() {
            Some(part) => part,
            None => match sentence.parts.pop() {
                Some(chunk) => self.part(&chunk, voice, sentence.chance)?,
                None => return Ok(More::End),
            },
        };
        let mut frames = Vec::with_capacity(AT_ONCE);
        let mut is_over = false;
        while frames.len() < AT_ONCE && !is_over {
            if part.left == 0 {
                return Ok(More::Lost);
            }
            part.left -= 1;
            let input = part.last.as_ref().map_or(StepInput::Bos { batch: 1 }, StepInput::Latent);
            let (frame, is_end) = self.network.generate_step(&mut part.state, input, &mut part.chance)?;
            is_over = part.end.should_stop(is_end);
            frames.push(frame.clone());
            part.last = Some(frame);
        }
        let frames = Tensor::cat(&frames.iter().collect::<Vec<_>>(), 1)?;
        let mut sound = self.network.decode_latent(&frames, &mut part.sound)?.to_vec()?;
        part.fade.apply(&mut sound);
        if !is_over {
            sentence.part = Some(part);
        }
        Ok(More::Sound(sound))
    }

    fn part(&self, chunk: &Chunk, voice: &Heard, chance: u64) -> ptts::Result<Part> {
        let voice = &voice.0.flow_lm_state;
        let heard = voice.transformer_state.layer_states.iter().find_map(|layer| match layer {
            ptts::transformer::LayerAttentionState::FlowLm(layer) => Some(layer.current_end),
            ptts::transformer::LayerAttentionState::Mimi(_) => None,
        });
        // A copy with room for the text and for all that can be said of it. A mere clone would share it.
        let room = heard.unwrap_or(0) + chunk.tokens.len() + chunk.frame_budget + 1;
        let mut state = TTSState {
            flow_lm_state: FlowLMState::new(
                voice.transformer_state.with_seq_budget(room)?,
                voice.conditions.clone(),
            ),
        };
        self.network.prompt_text_and_bos(&mut state, &chunk.tokens)?;
        Ok(Part {
            state,
            sound: self.network.init_mimi_state(1)?,
            last: None,
            chance: NormalRng::new(TEMPERATURE, SEED.wrapping_add(chance))?,
            end: EosPolicy::new(chunk.frames_after_eos),
            left: chunk.frame_budget,
            fade: FadeIn::new(self.network.sample_rate()),
        })
    }
}

struct NoTokens;

impl Tokenizer for NoTokens {
    fn encode(&self, _text: &str) -> xn::Result<Vec<u32>> {
        Err(xn::Error::msg("the text is cut elsewhere"))
    }

    fn decode(&self, _tokens: &[u32]) -> xn::Result<String> {
        Err(xn::Error::msg("the text is cut elsewhere"))
    }
}
