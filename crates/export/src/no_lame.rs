//! What stands in LAME's place in a build without it: an encoder that cannot be had.

use crate::ExportError;

pub enum Encoder {}

impl Encoder {
    pub fn new() -> Result<Self, ExportError> {
        Err(ExportError::NoMp3)
    }

    pub fn encode(&mut self, _samples: &[f32], _mp3: &mut Vec<u8>) -> Result<(), ExportError> {
        match *self {}
    }

    pub fn finish(self, _mp3: &mut Vec<u8>) -> Result<Vec<u8>, ExportError> {
        match self {}
    }
}
