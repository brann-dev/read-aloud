//! LAME, through its safe wrapper.
//!
//! The files are 96 kbit/s, constant, one channel at the 24 kHz of the voice.
//!
//! - **96 kbit/s** is 4 bits for each sample; the 128 kbit/s at 44.1 kHz that LibriVox asks for
//!   its audiobooks is 2.9. 64 would be 2.7 and a third smaller, with more noise
//!   (docs/results/export.md). It is not taken, because nobody has compared the two by ear.
//! - **Constant**, because with a varying rate a player finds a place in a long file only
//!   roughly, and some show a wrong length.
//! - **24 kHz** is as the voice comes. LAME cuts nothing off below 12 kHz at this rate, and
//!   changing to 44.1 kHz would only spread the same bits over more samples.
//! - **LAME's quality setting** is 3, its own default. Those that it calls better take longer and
//!   gave speech more noise and not less.

use mp3lame_encoder::{
    Bitrate, BuildError, Builder, FlushGap, Mode, MonoPcm, Quality, max_required_buffer_size,
};

use crate::{ExportError, SAMPLE_RATE};

/// Samples given to LAME at once. It keeps the buffer small, however long the pieces are that
/// the sound comes in.
const AT_ONCE: usize = SAMPLE_RATE as usize;

pub struct Encoder {
    lame: mp3lame_encoder::Encoder,
    samples: Vec<f32>,
}

impl Encoder {
    pub fn new() -> Result<Self, ExportError> {
        let lame = build().map_err(|error| ExportError::Encoder(error.to_string()))?;
        Ok(Self { lame, samples: Vec::with_capacity(AT_ONCE) })
    }

    /// Appends what is ready of the MP3 to `mp3`.
    pub fn encode(&mut self, samples: &[f32], mp3: &mut Vec<u8>) -> Result<(), ExportError> {
        for piece in samples.chunks(AT_ONCE) {
            self.samples.clear();
            // LAME is C, and looks sizes up in tables by what it computes from the samples: it
            // is never given something that is not a number.
            self.samples.extend(
                piece.iter().map(|sample| if sample.is_nan() { 0.0 } else { sample.clamp(-1.0, 1.0) }),
            );
            mp3.reserve(max_required_buffer_size(piece.len()));
            self.lame.encode_to_vec(MonoPcm(&self.samples), mp3).map_err(failed)?;
        }
        Ok(())
    }

    /// Appends the rest of the MP3 to `mp3`. Returns the frame that belongs in the place of the
    /// first one, which LAME has only kept free: it says how long the sound is and how much
    /// silence the encoder added at both ends, and can only be known now.
    pub fn finish(mut self, mp3: &mut Vec<u8>) -> Result<Vec<u8>, ExportError> {
        mp3.reserve(max_required_buffer_size(0));
        self.lame.flush_to_vec::<FlushGap>(mp3).map_err(failed)?;
        let mut first = Vec::with_capacity(self.lame.lame_tag_size());
        self.lame.lame_tag_encode_to_vec(&mut first);
        Ok(first)
    }
}

fn build() -> Result<mp3lame_encoder::Encoder, BuildError> {
    Builder::new()
        .ok_or(BuildError::NoMem)?
        .with_num_channels(1)?
        .with_mode(Mode::Mono)?
        .with_sample_rate(SAMPLE_RATE)?
        // Said, because LAME otherwise picks one that it finds fitting for the bit rate.
        .with_output_sample_rate(std::num::NonZeroU32::new(SAMPLE_RATE))?
        .with_brate(Bitrate::Kbps96)?
        .with_quality(Quality::VeryNice)?
        .build()
}

fn failed(error: mp3lame_encoder::EncodeError) -> ExportError {
    ExportError::Encoder(error.to_string())
}
