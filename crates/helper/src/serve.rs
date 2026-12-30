//! Answers what the app asks, one thing after another.
//!
//! Two threads: this one works, and another reads what is asked, so that a [`Ask::Stop`] and the end of
//! the input are noticed in the middle of the work.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::engine::{Ended, Engine, EngineError, Voice};
use crate::protocol::{self, Ask, Failure, Frame, FrameError, PROTOCOL, SAMPLE_RATE, Step, Tell, VoiceFrom};
use crate::resample::Resampler;

/// Said to nobody when a voice is got ready. With it the voice is worked out from its recording, and the
/// driver translates all of the work, which it otherwise would when somebody waits for the first sentence.
pub const TO_NOBODY: &str = "This is said to nobody, to have the voice ready.";

/// Longer than any paragraph should be. Ming leaves out words of what is too long for it, and says nothing
/// about that: how long its pieces are is the app's to see to.
const LONGEST_TEXT: usize = 8000;

/// Where the engine comes from. `None` when the helper was built without one.
pub type Speaks = Option<Result<Box<dyn Engine + Send>, EngineError>>;

/// Everything up to this id is not wanted any more.
#[derive(Default)]
struct Unwanted(AtomicU32);

impl Unwanted {
    fn has(&self, id: u32) -> bool {
        id <= self.0.load(Ordering::Acquire)
    }
}

/// Greets the app and then does what it asks until its input ends. `name` is what speaks here, and
/// `folder` the only one that voice files are opened in.
///
/// `ended` is called on the reading thread when the input ends or makes no sense: the app has gone, and
/// nobody waits for what is being made. In the program it does not come back.
pub fn serve(
    asked: impl Read + Send,
    told: impl Write,
    name: Option<&str>,
    speaks: Speaks,
    folder: &Path,
    ended: impl FnOnce(Result<(), FrameError>) + Send,
) -> Result<(), FrameError> {
    let unwanted = Unwanted::default();
    let (pass_on, work) = channel();
    std::thread::scope(|scope| {
        let unwanted = &unwanted;
        scope.spawn(move || ended(listen(asked, &pass_on, unwanted)));
        let mut worker = Worker { told, speaks, folder, open: false, voices: HashMap::new(), unwanted };
        let version = env!("CARGO_PKG_VERSION").to_string();
        worker.tell(&Tell::Hello { protocol: PROTOCOL, version, engine: name.map(str::to_string) })?;
        worker.work(&work)
    })
}

/// Reads until the input ends. What has to be done is passed on, and what is not wanted noted at once.
fn listen(mut asked: impl Read, pass_on: &Sender<Frame<Ask>>, unwanted: &Unwanted) -> Result<(), FrameError> {
    while let Some(frame) = protocol::read::<Ask>(&mut asked)? {
        if let Frame::Message(Ask::Stop { id }) = frame {
            unwanted.0.fetch_max(id, Ordering::AcqRel);
        } else if pass_on.send(frame).is_err() {
            break;
        }
    }
    Ok(())
}

struct Worker<'a, Told> {
    told: Told,
    speaks: Speaks,
    folder: &'a Path,
    open: bool,
    voices: HashMap<String, Voice>,
    unwanted: &'a Unwanted,
}

impl<Told: Write> Worker<'_, Told> {
    fn work(&mut self, asked: &Receiver<Frame<Ask>>) -> Result<(), FrameError> {
        while let Ok(frame) = asked.recv() {
            let failed = match frame {
                Frame::Sound { .. } => Err(asked_wrong("a recording without a voice")),
                Frame::Message(Ask::Stop { .. }) => Ok(()),
                Frame::Message(Ask::Cards) => self.cards()?,
                Frame::Message(Ask::Open { engine, file, card }) => {
                    self.tell(&Tell::GettingReady { step: Step::Loading })?;
                    let opened = self.open(engine, &file, card);
                    if opened.is_ok() {
                        self.tell(&Tell::Open)?;
                    }
                    opened
                }
                Frame::Message(Ask::Voice { name, from: VoiceFrom::BuiltIn { voice } }) => {
                    self.voice(name, Voice::BuiltIn(voice))?
                }
                Frame::Message(Ask::Voice { name, from: VoiceFrom::Recording { words } }) => {
                    match asked.recv() {
                        Ok(Frame::Sound { id: 0, samples }) => {
                            self.voice(name, Voice::Recorded { recording: samples, words })?
                        }
                        _ => Err(asked_wrong("a voice without its recording")),
                    }
                }
                Frame::Message(Ask::Speak { id, voice, pieces, take }) => {
                    if let Err(error) = self.speak(id, &voice, &pieces, take)? {
                        self.failed(Some(id), error)?;
                    }
                    Ok(())
                }
            };
            if let Err(error) = failed {
                self.failed(None, error)?;
            }
        }
        Ok(())
    }

    fn tell(&mut self, tell: &Tell) -> Result<(), FrameError> {
        protocol::write(&mut self.told, tell)
    }

    fn failed(&mut self, id: Option<u32>, error: EngineError) -> Result<(), FrameError> {
        self.tell(&Tell::Failed { id, failure: error.failure, reason: error.reason })
    }

    fn cards(&mut self) -> Result<Result<(), EngineError>, FrameError> {
        match engine(&mut self.speaks).and_then(Engine::cards) {
            Ok(cards) => self.tell(&Tell::Cards { cards }).map(Ok),
            Err(error) => Ok(Err(error)),
        }
    }

    fn open(&mut self, kind: protocol::EngineKind, file: &str, card: Option<u32>) -> Result<(), EngineError> {
        self.open = false;
        self.voices.clear();
        let engine = engine(&mut self.speaks)?;
        let path = voice_file(self.folder, file)?;
        engine.open(kind, &path, card)?;
        self.open = true;
        Ok(())
    }

    fn voice(&mut self, name: String, voice: Voice) -> Result<Result<(), EngineError>, FrameError> {
        self.tell(&Tell::GettingReady { step: Step::Preparing })?;
        if !self.open {
            return Ok(Err(asked_wrong("a voice before a voice file")));
        }
        let is_there = match &voice {
            Voice::BuiltIn(name) => !name.trim().is_empty(),
            Voice::Recorded { recording, words } => !recording.is_empty() && !words.trim().is_empty(),
        };
        if !is_there {
            return Ok(Err(asked_wrong("a voice without a name, or without its recording or its words")));
        }
        let mut anything = false;
        let ready = engine(&mut self.speaks).and_then(|engine| {
            engine.speak(&voice, TO_NOBODY, 0, &mut |samples, _| {
                anything |= !samples.is_empty();
                true
            })
        });
        match ready {
            Err(error) => return Ok(Err(error)),
            Ok(_) if !anything => {
                return Ok(Err(EngineError::new(Failure::Engine, "the voice made no sound")));
            }
            Ok(_) => {}
        }
        self.voices.insert(name.clone(), voice);
        self.tell(&Tell::Voice { name }).map(Ok)
    }

    fn speak(
        &mut self,
        id: u32,
        voice: &str,
        pieces: &[String],
        take: u32,
    ) -> Result<Result<(), EngineError>, FrameError> {
        let Some(voice) = self.voices.get(voice) else {
            return Ok(Err(asked_wrong("a voice that was not made ready")));
        };
        if pieces.iter().any(|piece| piece.len() > LONGEST_TEXT) {
            return Ok(Err(asked_wrong("a piece that is too long")));
        }
        for (piece, text) in (0_u32..).zip(pieces) {
            if self.unwanted.has(id) {
                break;
            }
            protocol::write(&mut self.told, &Tell::Piece { id, piece })?;
            let mut samples = 0;
            let mut trouble = None;
            let mut resampler: Option<Resampler> = None;
            let mut hand_over = |told: &mut Told, sound: &[f32]| {
                if !sound.is_empty() {
                    samples += sound.len() as u64;
                    protocol::write_sound(told, id, sound)?;
                }
                Ok::<_, FrameError>(())
            };
            // Nothing to say in it, only marks: the engines would make something up.
            if text.chars().any(char::is_alphanumeric) {
                let (told, unwanted) = (&mut self.told, self.unwanted);
                let said = engine(&mut self.speaks).and_then(|engine| {
                    engine.speak(voice, text, take, &mut |sound, rate| {
                        if unwanted.has(id) {
                            return false;
                        }
                        let resampler = resampler.get_or_insert_with(|| Resampler::new(rate, SAMPLE_RATE));
                        match hand_over(told, &resampler.push(sound)) {
                            Ok(()) => true,
                            Err(error) => {
                                trouble = Some(error);
                                false
                            }
                        }
                    })
                });
                if let Some(error) = trouble {
                    return Err(error);
                }
                match said {
                    Err(error) => return Ok(Err(error)),
                    Ok(Ended::BrokenOff) => break,
                    Ok(Ended::Said) => {}
                }
                if let Some(resampler) = resampler {
                    hand_over(&mut self.told, &resampler.finish())?;
                }
            }
            protocol::write(&mut self.told, &Tell::PieceEnd { id, piece, samples })?;
        }
        let end = if self.unwanted.has(id) { Tell::Stopped { id } } else { Tell::Said { id } };
        self.tell(&end).map(Ok)
    }
}

fn engine(speaks: &mut Speaks) -> Result<&mut (dyn Engine + Send + 'static), EngineError> {
    match speaks {
        Some(Ok(engine)) => Ok(engine.as_mut()),
        Some(Err(error)) => Err(error.clone()),
        None => Err(EngineError::new(Failure::NoEngine, "this helper was built without an engine")),
    }
}

fn asked_wrong(reason: &str) -> EngineError {
    EngineError::new(Failure::Asked, reason)
}

/// A voice file by its name. It has to be a file of that very folder, and to begin as such files do: what
/// else is wrong with it the library finds out, but some of that it does not survive.
fn voice_file(folder: &Path, name: &str) -> Result<PathBuf, EngineError> {
    let mut parts = Path::new(name).components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
        return Err(asked_wrong("a voice file that is not in the folder"));
    }
    let path = folder.join(name);
    let missing = |error: std::io::Error| EngineError::new(Failure::FileMissing, error.to_string());
    let mut file = std::fs::File::open(&path).map_err(missing)?;
    let mut mark = [0; 4];
    match file.read_exact(&mut mark) {
        Ok(()) if &mark == b"GGUF" => Ok(path),
        _ => Err(EngineError::new(Failure::FileWrong, "it does not begin as a voice file")),
    }
}

#[cfg(test)]
mod tests;
