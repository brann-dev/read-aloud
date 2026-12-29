//! The model's `config.json`: its sizes and its two alphabets.

use crate::LoadError;
use serde::Deserialize;

// The first four numbers of both alphabets are marks, not characters. misaki has these
// written into its code, so the config is held to them.
/// Opens a word, and is what the decoder starts from.
pub const START: usize = 1;
/// Closes a word and an answer.
pub const END: usize = 2;
/// A letter that is not in the alphabet.
pub const UNKNOWN: usize = 3;
/// Everything from here on is a character.
pub const FIRST_CHARACTER: usize = 4;

/// The longest answer, with the start mark in front and the end mark behind. This is in no
/// file of the model: misaki sets no length, and the `transformers` library then allows 20
/// tokens after the start mark and makes the last of them the end mark.
pub const MAX_LENGTH: usize = 21;

#[derive(Deserialize)]
pub struct Config {
    pub vocab_size: usize,
    pub d_model: usize,
    pub max_position_embeddings: usize,
    pub encoder_layers: usize,
    pub encoder_attention_heads: usize,
    pub encoder_ffn_dim: usize,
    pub decoder_layers: usize,
    pub decoder_attention_heads: usize,
    pub decoder_ffn_dim: usize,
    pub grapheme_chars: String,
    pub phoneme_chars: String,
    activation_function: String,
    scale_embedding: bool,
    decoder_start_token_id: usize,
    eos_token_id: usize,
    forced_eos_token_id: usize,
}

impl Config {
    /// Reads the config and refuses one that asks for something `network` does not do.
    pub fn parse(json: &str) -> Result<Self, LoadError> {
        let config: Self = serde_json::from_str(json).map_err(LoadError::Config)?;
        let heads_fit = |heads: usize| heads > 0 && config.d_model.is_multiple_of(heads);
        let checks = [
            (config.activation_function == "gelu", "activation_function", config.activation_function.clone()),
            (!config.scale_embedding, "scale_embedding", config.scale_embedding.to_string()),
            (
                config.decoder_start_token_id == START,
                "decoder_start_token_id",
                config.decoder_start_token_id.to_string(),
            ),
            (config.eos_token_id == END, "eos_token_id", config.eos_token_id.to_string()),
            (
                config.forced_eos_token_id == END,
                "forced_eos_token_id",
                config.forced_eos_token_id.to_string(),
            ),
            (
                config.max_position_embeddings >= MAX_LENGTH,
                "max_position_embeddings",
                config.max_position_embeddings.to_string(),
            ),
            (config.d_model > 0, "d_model", config.d_model.to_string()),
            (
                heads_fit(config.encoder_attention_heads),
                "encoder_attention_heads",
                config.encoder_attention_heads.to_string(),
            ),
            (
                heads_fit(config.decoder_attention_heads),
                "decoder_attention_heads",
                config.decoder_attention_heads.to_string(),
            ),
            (
                config.vocab_size >= FIRST_CHARACTER
                    && config.grapheme_chars.chars().count() <= config.vocab_size,
                "vocab_size",
                config.vocab_size.to_string(),
            ),
        ];
        for (supported, field, found) in checks {
            if !supported {
                return Err(LoadError::Unsupported { field, found });
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../data/us/config.json");

    #[test]
    fn a_config_the_network_cannot_follow_is_refused() {
        assert!(Config::parse(REAL).is_ok());
        for (from, to, name) in [
            ("\"gelu\"", "\"relu\"", "activation_function"),
            ("\"scale_embedding\": false", "\"scale_embedding\": true", "scale_embedding"),
            ("\"max_position_embeddings\": 64", "\"max_position_embeddings\": 1", "max_position_embeddings"),
            ("\"encoder_attention_heads\": 1", "\"encoder_attention_heads\": 0", "encoder_attention_heads"),
            ("\"decoder_attention_heads\": 1", "\"decoder_attention_heads\": 3", "decoder_attention_heads"),
            ("\"vocab_size\": 63", "\"vocab_size\": 58", "vocab_size"),
        ] {
            let changed = REAL.replace(from, to);
            assert_ne!(changed, REAL, "{name} is not in the config as expected");
            match Config::parse(&changed) {
                Err(LoadError::Unsupported { field, .. }) => assert_eq!(field, name),
                Err(other) => panic!("{name}: {other}"),
                Ok(_) => panic!("{name} was accepted"),
            }
        }
    }

    #[test]
    fn a_broken_config_is_an_error() {
        assert!(matches!(Config::parse("{"), Err(LoadError::Config(_))));
        assert!(matches!(Config::parse("{}"), Err(LoadError::Config(_))));
    }
}
