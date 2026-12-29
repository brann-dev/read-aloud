//! Kokoro's voice files.
//!
//! A voice is 510 rows of 256 numbers: one "style" for every length of input, from one
//! sound to 510. The model is given the row for the length it is about to speak.

use std::path::Path;

use crate::speech::SpeechError;

const ROWS: usize = 510;
pub(crate) const STYLE_WIDTH: usize = 256;

#[derive(Debug)]
pub(crate) struct VoicePack {
    values: Vec<f32>,
}

impl VoicePack {
    /// Reads a voice file: 510 x 256 little-endian 32-bit floats and nothing else.
    pub(crate) fn read(path: &Path) -> Result<Self, SpeechError> {
        let bytes = std::fs::read(path).map_err(|error| SpeechError::VoiceFile {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
        Self::from_bytes(&bytes).map_err(|reason| SpeechError::VoiceFile { path: path.to_path_buf(), reason })
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let expected = ROWS * STYLE_WIDTH * 4;
        if bytes.len() != expected {
            return Err(format!("it is {} bytes long, and a voice is {expected}", bytes.len()));
        }
        let values: Vec<f32> =
            bytes.as_chunks::<4>().0.iter().map(|four| f32::from_le_bytes(*four)).collect();
        if values.iter().any(|value| !value.is_finite()) {
            return Err("it holds numbers that are not finite".to_string());
        }
        Ok(Self { values })
    }

    /// The style for an input of `tokens` sounds. Upstream Kokoro takes row `tokens - 1`;
    /// lengths outside 1 to 510 take the nearest row.
    pub(crate) fn style(&self, tokens: usize) -> &[f32] {
        let row = tokens.clamp(1, ROWS) - 1;
        &self.values[row * STYLE_WIDTH..(row + 1) * STYLE_WIDTH]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> VoicePack {
        let mut bytes = Vec::with_capacity(ROWS * STYLE_WIDTH * 4);
        for row in 0..ROWS {
            for _ in 0..STYLE_WIDTH {
                bytes.extend_from_slice(&(row as f32).to_le_bytes());
            }
        }
        VoicePack::from_bytes(&bytes).expect("a well-formed voice")
    }

    #[test]
    fn the_row_follows_the_length() {
        let pack = pack();
        assert_eq!(pack.style(1)[0], 0.0);
        assert_eq!(pack.style(42)[STYLE_WIDTH - 1], 41.0);
        assert_eq!(pack.style(510)[0], 509.0);
    }

    #[test]
    fn lengths_outside_the_table_take_the_nearest_row() {
        let pack = pack();
        assert_eq!(pack.style(0)[0], 0.0);
        assert_eq!(pack.style(9_999)[0], 509.0);
    }

    #[test]
    fn a_file_of_the_wrong_size_is_refused() {
        assert!(VoicePack::from_bytes(&[0; 1000]).is_err());
    }

    #[test]
    fn a_file_with_a_number_that_is_not_finite_is_refused() {
        let mut bytes = vec![0_u8; ROWS * STYLE_WIDTH * 4];
        bytes[..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(VoicePack::from_bytes(&bytes).is_err());
    }
}
