//! What the app and the helper say to each other.
//!
//! Both ways it is a row of frames: the four bytes `RAv1`, one byte that says what it is, the length of
//! the rest as four bytes, the lowest first, and the rest. `{` is a message in JSON, an [`Ask`] or a
//! [`Tell`]; `~` is sound, of which the first four bytes say what it belongs to and the others are samples,
//! four bytes each. The bytes at the beginning are there because a driver may print something of its own:
//! that is an error then, and not the length of a frame.
//!
//! ```text
//! helper  Hello                                      once, unasked
//! app     Cards                                      helper  Cards
//! app     Open                                       helper  GettingReady(Loading), Open
//! app     Voice, and its recording if it has one     helper  GettingReady(Preparing), Voice
//! app     Speak { id, pieces, take }                 helper  Piece, sound..., PieceEnd, Piece, ... Said
//! app     Stop { id }                                helper  Stopped, instead of Said
//! ```
//!
//! What was asked is done one after another. Only [`Ask::Stop`] is heeded at once. Whatever cannot be
//! done is answered with [`Tell::Failed`], and the helper goes on.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

/// Goes up when either side would misunderstand the other.
pub const PROTOCOL: u32 = 1;

/// Samples a second, of everything that goes over in either direction. One channel.
pub const SAMPLE_RATE: u32 = 24_000;

const MARK: [u8; 4] = *b"RAv1";
const MESSAGE: u8 = b'{';
const SOUND: u8 = b'~';
/// Longer than any message or stretch of sound: a minute of it is 6 MB.
const LONGEST: u32 = 16 * 1024 * 1024;

/// What the app asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "kebab-case")]
pub enum Ask {
    /// What this computer has to make the voices on.
    Cards,
    /// Opens a voice file, in place of the one that is open.
    Open {
        engine: EngineKind,
        /// Its name in the folder that the helper was started with. Not a path.
        file: String,
        /// The number of one of the [`Card`]s. Without one, the processor does the work.
        card: Option<u32>,
    },
    /// Gets a voice ready, to be asked for by this name.
    Voice { name: String, from: VoiceFrom },
    /// Speaks pieces one after another. `id` is higher than any before it.
    ///
    /// No piece is said in the light of those before it. For one to be said once more in another way, it is
    /// asked for by itself with another `take`: 0, and then 1, 2 and so on. Ming says the same piece in the
    /// same take alike to the sample, every time. Qwen does so only if the helper has spoken the same
    /// things since its start: what it made room for before changes the last digits, and those the draw.
    Speak { id: u32, voice: String, pieces: Vec<String>, take: u32 },
    /// Leaves off speaking `id` and everything before it. Nothing happens when that has been said.
    Stop { id: u32 },
}

/// Where a voice comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "kebab-case")]
pub enum VoiceFrom {
    /// One that the voice file has in it, by the name that it has there. Only Ming has some.
    BuiltIn { voice: String },
    /// A recording, which is the frame of sound after the message, and belongs to 0.
    Recording {
        /// What is said in it, word for word.
        words: String,
    },
}

/// What the helper tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tell", rename_all = "kebab-case")]
pub enum Tell {
    Hello {
        protocol: u32,
        version: String,
        /// What speaks in it. Nothing in a helper that was built without.
        engine: Option<String>,
    },
    Cards {
        cards: Vec<Card>,
    },
    /// Something that takes a while has begun, and what it is.
    GettingReady {
        step: Step,
    },
    Open,
    Voice {
        name: String,
    },
    /// The sound of this piece begins.
    Piece {
        id: u32,
        piece: u32,
    },
    /// All of its sound has been sent, and it was exactly so much. The next piece begins with the sample
    /// after it.
    PieceEnd {
        id: u32,
        piece: u32,
        samples: u64,
    },
    Said {
        id: u32,
    },
    Stopped {
        id: u32,
    },
    Failed {
        /// What was being spoken, if something was.
        id: Option<u32>,
        failure: Failure,
        /// For whoever looks into it. Not for the person.
        reason: String,
    },
}

/// Which of the two the voice file is for. Both sizes of Qwen are one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EngineKind {
    Ming,
    Qwen,
}

/// A graphics card that the voices can be made on. One that is too old for that, with less than
/// Vulkan 1.2 or without 16-bit numbers in its memory, is not told of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Card {
    pub number: u32,
    pub name: String,
    pub kind: CardKind,
    /// Nothing where the driver does not say. For a part of the processor it is what it may take
    /// of the computer's own.
    pub memory_mb: Option<u64>,
    /// How much of it nobody uses now, as the driver sees it.
    pub free_mb: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CardKind {
    /// With memory of its own.
    Separate,
    /// A part of the processor.
    BuiltIn,
    /// Apple's, which share the computer's memory and are quick all the same.
    Apple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// The voice file is read and put on the card.
    Loading,
    /// The voice is worked out from its recording. The very first time on a computer the driver also
    /// translates the work for its card, which takes a quarter of a minute and is kept.
    Preparing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Failure {
    /// This helper was built without anything that speaks, or its library is not where it should be.
    NoEngine,
    /// There is no such file in the folder.
    FileMissing,
    /// It is there and is no voice file, or a damaged one, or one of another engine.
    FileWrong,
    /// Something was asked that has to come after something else, or makes no sense.
    Asked,
    /// The engine could not do it. Too little memory on the card is the likeliest reason.
    Engine,
}

/// One frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame<Message> {
    Message(Message),
    Sound {
        /// The [`Ask::Speak`] it was made for, and 0 for the recording of a voice.
        id: u32,
        samples: Vec<f32>,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("something else than the helper's own words came from it")]
    NotOurs,
    #[error("a frame of {0} bytes is too long")]
    TooLong(u32),
    #[error("a message could not be understood: {0}")]
    Message(#[from] serde_json::Error),
    #[error("a stretch of sound is damaged")]
    Sound,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Reads one frame, and gives `None` where the other side has closed.
pub fn read<Message: for<'a> Deserialize<'a>>(
    from: &mut impl Read,
) -> Result<Option<Frame<Message>>, FrameError> {
    let mut head = [0; 9];
    if from.read(&mut head[..1])? == 0 {
        return Ok(None);
    }
    from.read_exact(&mut head[1..])?;
    let [m0, m1, m2, m3, kind, l0, l1, l2, l3] = head;
    if [m0, m1, m2, m3] != MARK {
        return Err(FrameError::NotOurs);
    }
    let length = u32::from_le_bytes([l0, l1, l2, l3]);
    if length > LONGEST {
        return Err(FrameError::TooLong(length));
    }
    let mut body = vec![0; length as usize];
    from.read_exact(&mut body)?;
    match kind {
        MESSAGE => Ok(Some(Frame::Message(serde_json::from_slice(&body)?))),
        SOUND => {
            let (id, samples) = body.split_first_chunk::<4>().ok_or(FrameError::Sound)?;
            let (samples, []) = samples.as_chunks::<4>() else {
                return Err(FrameError::Sound);
            };
            let samples = samples.iter().map(|sample| f32::from_le_bytes(*sample)).collect();
            Ok(Some(Frame::Sound { id: u32::from_le_bytes(*id), samples }))
        }
        _ => Err(FrameError::NotOurs),
    }
}

/// Writes a message, and hands it over at once.
pub fn write(to: &mut impl Write, message: &impl Serialize) -> Result<(), FrameError> {
    let body = serde_json::to_vec(message)?;
    frame(to, MESSAGE, &body)
}

/// Writes a stretch of sound, and hands it over at once.
pub fn write_sound(to: &mut impl Write, id: u32, samples: &[f32]) -> Result<(), FrameError> {
    let mut body = Vec::with_capacity(4 + samples.len() * 4);
    body.extend(id.to_le_bytes());
    body.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    frame(to, SOUND, &body)
}

fn frame(to: &mut impl Write, kind: u8, body: &[u8]) -> Result<(), FrameError> {
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    if length > LONGEST {
        return Err(FrameError::TooLong(length));
    }
    to.write_all(&MARK)?;
    to.write_all(&[kind])?;
    to.write_all(&length.to_le_bytes())?;
    to.write_all(body)?;
    Ok(to.flush()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(message: &Tell) -> Tell {
        let mut bytes = Vec::new();
        write(&mut bytes, message).expect("it is written");
        match read(&mut bytes.as_slice()) {
            Ok(Some(Frame::Message(back))) => back,
            other => panic!("not a message: {other:?}"),
        }
    }

    #[test]
    fn what_is_told_arrives_as_it_was_told() {
        let card = Card {
            number: 1,
            name: "Some Card \"Ti\"\n".into(),
            kind: CardKind::BuiltIn,
            memory_mb: Some(8192),
            free_mb: None,
        };
        for tell in [
            Tell::Hello { protocol: PROTOCOL, version: "0.1.0".into(), engine: None },
            Tell::Cards { cards: vec![card] },
            Tell::GettingReady { step: Step::Preparing },
            Tell::Open,
            Tell::PieceEnd { id: 7, piece: 2, samples: 1 << 40 },
            Tell::Failed { id: Some(7), failure: Failure::FileWrong, reason: "é".into() },
        ] {
            assert_eq!(round(&tell), tell);
        }
    }

    #[test]
    fn sound_arrives_sample_for_sample_and_the_end_is_no_error() {
        let samples = vec![0.0, -1.0, 0.25, f32::MIN_POSITIVE];
        let mut bytes = Vec::new();
        write_sound(&mut bytes, 9, &samples).expect("it is written");
        let mut from = bytes.as_slice();
        assert_eq!(read::<Tell>(&mut from).expect("it is a frame"), Some(Frame::Sound { id: 9, samples }));
        assert_eq!(read::<Tell>(&mut from).expect("nothing is no error"), None);
    }

    #[test]
    fn what_is_not_ours_is_an_error_and_no_length() {
        let printed = b"ggml_vulkan: Found 1 Vulkan devices:\n";
        assert!(matches!(read::<Tell>(&mut printed.as_slice()), Err(FrameError::NotOurs)));

        let mut long = Vec::from(*b"RAv1{");
        long.extend(u32::MAX.to_le_bytes());
        assert!(matches!(read::<Tell>(&mut long.as_slice()), Err(FrameError::TooLong(u32::MAX))));

        let mut unknown = Vec::new();
        write(&mut unknown, &serde_json::json!({ "tell": "a joke" })).expect("it is written");
        assert!(matches!(read::<Tell>(&mut unknown.as_slice()), Err(FrameError::Message(_))));
    }

    #[test]
    fn a_frame_that_breaks_off_is_an_error_wherever_that_is() {
        let mut whole = Vec::new();
        write_sound(&mut whole, 1, &[0.5; 10]).expect("it is written");
        for length in 1..whole.len() {
            let read = read::<Tell>(&mut &whole[..length]);
            assert!(matches!(read, Err(FrameError::Io(_))), "{length} bytes: {read:?}");
        }
        // And so is one whose samples are not all whole.
        whole[5] -= 1;
        whole.pop();
        assert!(matches!(read::<Tell>(&mut whole.as_slice()), Err(FrameError::Sound)));
    }
}
