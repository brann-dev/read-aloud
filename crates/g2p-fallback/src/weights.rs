//! Reads a `.safetensors` file: eight bytes with the header's length, a JSON header that
//! gives each tensor's type, shape and place, then the numbers, little-endian.
//! The format: <https://github.com/huggingface/safetensors#format>.

use crate::LoadError;
use serde::Deserialize;
use std::collections::HashMap;

pub struct Weights<'a> {
    tensors: HashMap<String, Entry>,
    data: &'a [u8],
}

#[derive(Deserialize)]
struct Header {
    #[serde(rename = "__metadata__")]
    _metadata: Option<HashMap<String, String>>,
    #[serde(flatten)]
    tensors: HashMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: (usize, usize),
}

impl<'a> Weights<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Self, LoadError> {
        let (length, rest) = file.split_first_chunk().ok_or(LoadError::Truncated)?;
        let length = usize::try_from(u64::from_le_bytes(*length)).map_err(|_| LoadError::Truncated)?;
        let (header, data) = rest.split_at_checked(length).ok_or(LoadError::Truncated)?;
        let header: Header = serde_json::from_slice(header).map_err(LoadError::Header)?;
        Ok(Self { tensors: header.tensors, data })
    }

    /// The numbers of one tensor, row by row. It must have exactly this shape.
    pub fn tensor(&self, name: &str, shape: &[usize]) -> Result<Vec<f32>, LoadError> {
        let entry = (self.tensors.get(name)).ok_or_else(|| LoadError::MissingTensor(name.to_owned()))?;
        if entry.dtype != "F32" || entry.shape != shape {
            return Err(LoadError::WrongTensor {
                name: name.to_owned(),
                expected: format!("F32 {shape:?}"),
                found: format!("{} {:?}", entry.dtype, entry.shape),
            });
        }
        let (start, end) = entry.data_offsets;
        let bytes = self.data.get(start..end).ok_or(LoadError::Truncated)?;
        let (numbers, rest) = bytes.as_chunks();
        if !rest.is_empty() || numbers.len() != shape.iter().product::<usize>() {
            return Err(LoadError::Truncated);
        }
        Ok(numbers.iter().copied().map(f32::from_le_bytes).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(header: &str, data: &[u8]) -> Vec<u8> {
        let mut file = (header.len() as u64).to_le_bytes().to_vec();
        file.extend(header.as_bytes());
        file.extend(data);
        file
    }

    const HEADER: &str =
        r#"{"__metadata__":{"format":"pt"},"a":{"dtype":"F32","shape":[2],"data_offsets":[0,8]}}"#;

    #[test]
    fn reads_a_tensor() {
        let bytes = [1.5f32.to_le_bytes(), (-2.0f32).to_le_bytes()].concat();
        let file = file(HEADER, &bytes);
        let weights = Weights::parse(&file).unwrap();
        assert_eq!(weights.tensor("a", &[2]).unwrap(), [1.5, -2.0]);
        assert!(matches!(weights.tensor("b", &[2]), Err(LoadError::MissingTensor(_))));
        assert!(matches!(weights.tensor("a", &[1, 2]), Err(LoadError::WrongTensor { .. })));
    }

    #[test]
    fn a_broken_file_is_an_error() {
        for broken in [&[][..], &[1, 2, 3], &u64::MAX.to_le_bytes()] {
            assert!(matches!(Weights::parse(broken), Err(LoadError::Truncated)));
        }
        assert!(matches!(Weights::parse(&file("{", &[])), Err(LoadError::Header(_))));
        // The header promises eight bytes of numbers, and there are four.
        let short = file(HEADER, &[0; 4]);
        let weights = Weights::parse(&short).unwrap();
        assert!(matches!(weights.tensor("a", &[2]), Err(LoadError::Truncated)));
    }
}
