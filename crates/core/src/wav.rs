//! Sound files of the plainest kind: WAV with one channel of 16-bit samples. It is what the
//! recordings of the voices that come with the app are, and what the command-line tool writes.

use std::path::Path;

/// Mono audio, each sample from -1 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum WavError {
    #[error("it is not a WAV file")]
    NotWav,
    #[error("it ends in the middle")]
    CutOff,
    #[error("it is not 16-bit mono sound (format {format}, {channels} channels, {bits} bits)")]
    OtherFormat { format: u16, channels: u16, bits: u16 },
    #[error("it holds no sound")]
    NoSound,
    #[error("the sound is too long for a WAV file")]
    TooLong,
    #[error(transparent)]
    File(#[from] std::io::Error),
}

/// The format number for samples as they are, not compressed.
const PCM: u16 = 1;

pub fn read(path: &Path) -> Result<Sound, WavError> {
    from_bytes(&std::fs::read(path)?)
}

pub fn write(path: &Path, sound: &Sound) -> Result<(), WavError> {
    Ok(std::fs::write(path, to_bytes(sound)?)?)
}

/// A WAV file is a row of chunks, each a name of four letters, its length, and what is in
/// it. "fmt " says what the samples are, "data" has them, and any other is passed over.
pub fn from_bytes(bytes: &[u8]) -> Result<Sound, WavError> {
    let Some((b"RIFF", rest)) = bytes.split_first_chunk() else { return Err(WavError::NotWav) };
    let Some((_length, rest)) = rest.split_first_chunk::<4>() else { return Err(WavError::NotWav) };
    let Some((b"WAVE", mut rest)) = rest.split_first_chunk() else { return Err(WavError::NotWav) };

    let mut sample_rate = None;
    while let Some((name, after)) = rest.split_first_chunk::<4>() {
        let (length, after) = after.split_first_chunk::<4>().ok_or(WavError::CutOff)?;
        let length = usize::try_from(u32::from_le_bytes(*length)).map_err(|_| WavError::CutOff)?;
        let (chunk, after) = after.split_at_checked(length).ok_or(WavError::CutOff)?;
        match (name, sample_rate) {
            (b"fmt ", _) => sample_rate = Some(read_format(chunk)?),
            (b"data", Some(sample_rate)) => {
                let samples = chunk.as_chunks::<2>().0.iter();
                let samples = samples.map(|two| f32::from(i16::from_le_bytes(*two)) / FULL_SCALE).collect();
                return Ok(Sound { samples, sample_rate });
            }
            _ => {}
        }
        // A chunk of an odd length is followed by a byte that is not counted.
        rest = after.get(length % 2..).unwrap_or_default();
    }
    Err(WavError::NoSound)
}

/// The sample rate, if the samples are of the one kind that is read here.
fn read_format(chunk: &[u8]) -> Result<u32, WavError> {
    let (fields, _) = chunk.split_first_chunk::<16>().ok_or(WavError::CutOff)?;
    let short = |at: usize| u16::from_le_bytes([fields[at], fields[at + 1]]);
    let (format, channels, bits) = (short(0), short(2), short(14));
    if (format, channels, bits) != (PCM, 1, 16) {
        return Err(WavError::OtherFormat { format, channels, bits });
    }
    Ok(u32::from_le_bytes([fields[4], fields[5], fields[6], fields[7]]))
}

/// What is left of a file that [`to_bytes`] made without its first samples, as a file of its
/// own. With more than there are taken away it holds no sound.
pub fn without_first(file: &[u8], samples: usize) -> Vec<u8> {
    let (head, data) = file.split_at(HEAD_BYTES.min(file.len()));
    let data = data.get(samples.saturating_mul(2)..).unwrap_or_default();
    let mut bytes = Vec::with_capacity(head.len() + data.len());
    bytes.extend_from_slice(head);
    bytes.extend_from_slice(data);
    // It is shorter than it was, and that fitted.
    let length = u32::try_from(data.len()).unwrap_or(u32::MAX - 36);
    for (at, value) in [(4, length + 36), (HEAD_BYTES - 4, length)] {
        if let Some(field) = bytes.get_mut(at..at + 4) {
            field.copy_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}

/// What [`to_bytes`] writes before the samples.
const HEAD_BYTES: usize = 44;

/// What a sample of 1.0 is in 16 bits. The same both ways, so that a sound that is read and
/// written again stays as it is.
pub(crate) const FULL_SCALE: f32 = 32_767.0;

/// The whole file, as it would be on disk.
pub fn to_bytes(sound: &Sound) -> Result<Vec<u8>, WavError> {
    let data = u32::try_from(sound.samples.len() * 2).map_err(|_| WavError::TooLong)?;
    let whole = data.checked_add(36).ok_or(WavError::TooLong)?;
    let mut bytes = Vec::with_capacity(HEAD_BYTES + sound.samples.len() * 2);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&whole.to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&PCM.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&sound.sample_rate.to_le_bytes());
    bytes.extend_from_slice(&sound.sample_rate.saturating_mul(2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in &sound.samples {
        let value = (sample.clamp(-1.0, 1.0) * FULL_SCALE).round() as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound() -> Sound {
        Sound { samples: vec![0.0, 0.5, -1.0, 1.0, -0.25], sample_rate: 24_000 }
    }

    #[test]
    fn what_is_written_is_read_back() {
        let read = from_bytes(&to_bytes(&sound()).unwrap()).unwrap();
        assert_eq!(read.sample_rate, 24_000);
        assert_eq!(read.samples.len(), 5);
        for (read, written) in read.samples.iter().zip(sound().samples) {
            assert!((read - written).abs() < 0.0001, "{read} for {written}");
        }
        assert_eq!(from_bytes(&to_bytes(&read).unwrap()).unwrap(), read, "and stays as it is after that");
    }

    #[test]
    fn the_end_of_a_file_is_a_file_too() {
        let whole = to_bytes(&sound()).unwrap();
        assert_eq!(without_first(&whole, 0), whole);
        let end = from_bytes(&without_first(&whole, 2)).unwrap();
        assert_eq!(end.samples, from_bytes(&whole).unwrap().samples[2..]);
        assert_eq!(end.sample_rate, 24_000);
        for too_many in [5, 6, usize::MAX] {
            assert_eq!(from_bytes(&without_first(&whole, too_many)).unwrap().samples, [0.0; 0]);
        }
        assert!(without_first(b"RIFF", 1).len() <= 44, "and what is no file does no harm");
    }

    #[test]
    fn what_is_louder_than_full_scale_is_written_as_full_scale() {
        let loud = Sound { samples: vec![3.0, -3.0], sample_rate: 8000 };
        assert_eq!(from_bytes(&to_bytes(&loud).unwrap()).unwrap().samples, [1.0, -1.0]);
    }

    #[test]
    fn chunks_it_does_not_know_are_passed_over() {
        let plain = to_bytes(&sound()).unwrap();
        let mut more = plain[..12].to_vec();
        // Three bytes long, so there is one more that is not counted.
        more.extend_from_slice(b"LIST\x03\0\0\0abc\0");
        more.extend_from_slice(&plain[12..]);
        assert_eq!(from_bytes(&more).unwrap(), from_bytes(&plain).unwrap());
    }

    #[test]
    fn a_file_that_is_something_else_or_not_whole_is_refused() {
        let whole = to_bytes(&sound()).unwrap();
        assert!(matches!(from_bytes(b"ID3\x04 not this"), Err(WavError::NotWav)));
        assert!(matches!(from_bytes(b""), Err(WavError::NotWav)));
        assert!(matches!(from_bytes(&whole[..whole.len() - 1]), Err(WavError::CutOff)));
        assert!(matches!(from_bytes(&whole[..30]), Err(WavError::CutOff)));
        assert!(matches!(from_bytes(&whole[..36]), Err(WavError::NoSound)));
        let mut stereo = whole;
        stereo[22] = 2;
        assert!(matches!(from_bytes(&stereo), Err(WavError::OtherFormat { channels: 2, .. })));
    }
}
