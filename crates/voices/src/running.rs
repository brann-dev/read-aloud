//! One run of the helper: starting it, talking to it, and ending it. Nothing here waits without an end.
//!
//! Three threads belong to it, so that no pipe that is full or empty holds up whoever speaks: one writes
//! what is asked, one reads what is told, and one reads what is printed as errors, of which the last lines
//! are kept. They end by themselves when the helper does.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use readaloud_core::speech::Stop;
use readaloud_helper::protocol::{self, Ask, Frame, FrameError, PROTOCOL, Tell};

use crate::VoicesError;

/// Where everything is.
#[derive(Debug, Clone)]
pub struct Program {
    /// The helper itself.
    pub helper: PathBuf,
    /// The folder with audio.cpp's library.
    pub library: PathBuf,
    /// The folder with the voice files. The helper opens no other file.
    pub voices: PathBuf,
    /// A folder where a graphics driver may keep the work that it has translated for its card, so that this
    /// is done once and not at every start. Only drivers for Linux can be told; the others have a place of
    /// their own. Without one they use theirs as well.
    pub driver_cache: Option<PathBuf>,
}

/// How long something may take before the helper is taken to hang, and is ended.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// From the start to its first word. A virus scanner may look at the library first.
    pub greeting: Duration,
    /// A Mac translates the programs for its card before it can say anything about it: 15 s the first time,
    /// on GitHub's.
    pub cards: Duration,
    /// Reading a voice file of 3 GB from a slow disk.
    pub loading: Duration,
    /// Working out a voice, with all that the driver translates for its card the very first time.
    pub preparing: Duration,
    /// Until the first sound of a reading, and between one stretch of sound and the next. On a processor
    /// a stretch takes seconds.
    pub sound: Duration,
    /// Until it leaves off when it is told to.
    pub stopping: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            greeting: Duration::from_secs(30),
            cards: Duration::from_secs(120),
            loading: Duration::from_secs(180),
            preparing: Duration::from_secs(300),
            sound: Duration::from_secs(60),
            stopping: Duration::from_secs(5),
        }
    }
}

/// So many of the last lines that it printed as errors are kept, and so much of each.
const LINES_KEPT: usize = 12;
const LINE_KEPT: usize = 300;

/// What comes from the threads.
enum Event {
    Told(Frame<Tell>),
    /// Nothing more will come: it has ended, or says what cannot be understood.
    Over(Result<(), FrameError>),
    /// Whoever waits is to look whether it is asked to stop.
    Look,
}

pub(crate) struct Running {
    child: Option<Child>,
    asks: Sender<Vec<u8>>,
    events: Receiver<Event>,
    nudge: Sender<Event>,
    printed: Arc<Mutex<Vec<String>>>,
    /// Its version, and what speaks in it.
    pub greeting: (String, Option<String>),
}

impl Running {
    /// Starts the helper and waits for its greeting.
    pub fn start(program: &Program, patience: &Patience) -> Result<Self, VoicesError> {
        let not_started = |error: std::io::Error| VoicesError::NotStarted(error.to_string());
        let mut command = Command::new(&program.helper);
        command.arg("--library").arg(&program.library).arg("--voices").arg(&program.voices);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // Before it gives up, audio.cpp's library says why. After that it would call a debugger, and print
        // where it was in so many lines that the reason is not among the last ones.
        command.env("GGML_NO_BACKTRACE", "1");
        #[cfg(target_os = "linux")]
        if let Some(folder) = &program.driver_cache {
            // Without the folder a driver keeps nothing: no reason not to speak.
            let _ = std::fs::create_dir_all(folder);
            // NVIDIA's, which else throws old work away by the size of its whole folder, and Mesa's.
            command.env("__GL_SHADER_DISK_CACHE", "1").env("__GL_SHADER_DISK_CACHE_PATH", folder);
            command.env("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP", "1").env("MESA_SHADER_CACHE_DIR", folder);
        }
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: a program that is not for a window gets a black one otherwise.
            std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        }
        let mut child = command.spawn().map_err(not_started)?;
        let (Some(input), Some(mut output), Some(errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(VoicesError::NotStarted("it has no way to talk".to_string()));
        };

        let (asks, to_write) = channel::<Vec<u8>>();
        let (nudge, events) = channel();
        let printed = Arc::new(Mutex::new(Vec::new()));
        thread::spawn(move || {
            let mut input = input;
            // Ends when the helper has gone, or this side is dropped, which closes the helper's input.
            while let Ok(bytes) = to_write.recv() {
                if input.write_all(&bytes).and_then(|()| input.flush()).is_err() {
                    break;
                }
            }
        });
        let tell = nudge.clone();
        thread::spawn(move || {
            loop {
                let event = match protocol::read(&mut output) {
                    Ok(Some(frame)) => Event::Told(frame),
                    Ok(None) => Event::Over(Ok(())),
                    Err(error) => Event::Over(Err(error)),
                };
                let over = matches!(event, Event::Over(_));
                if tell.send(event).is_err() || over {
                    break;
                }
            }
        });
        let keep = Arc::clone(&printed);
        thread::spawn(move || {
            let mut errors = BufReader::new(errors);
            let mut line = Vec::new();
            while errors.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
                let text: String =
                    String::from_utf8_lossy(&line).trim_end().chars().take(LINE_KEPT).collect();
                line.clear();
                let mut kept = keep.lock().unwrap_or_else(PoisonError::into_inner);
                // What it says with every piece is said once here: other words are what tells something.
                if !text.is_empty() && !kept.contains(&text) {
                    if kept.len() == LINES_KEPT {
                        kept.remove(0);
                    }
                    kept.push(text);
                }
            }
        });

        let greeting = (String::new(), None);
        let mut running = Self { child: Some(child), asks, events, nudge, printed, greeting };
        let error = match running.wait(patience.greeting, "starting", None) {
            Ok(Frame::Message(Tell::Hello { protocol: PROTOCOL, version, engine })) => {
                running.greeting = (version, engine);
                return Ok(running);
            }
            Ok(Frame::Message(Tell::Hello { protocol, .. })) => VoicesError::OtherVersion(protocol),
            Ok(_) => VoicesError::NotUnderstood("it did not greet".to_string()),
            Err(error) => error,
        };
        // It may not even listen, and so would not notice that nobody wants it.
        running.kill();
        Err(error)
    }

    pub fn ask(&self, ask: &Ask) -> Result<(), VoicesError> {
        let mut bytes = Vec::new();
        protocol::write(&mut bytes, ask).map_err(not_understood)?;
        self.send(bytes);
        Ok(())
    }

    pub fn send_recording(&self, samples: &[f32]) -> Result<(), VoicesError> {
        let mut bytes = Vec::new();
        protocol::write_sound(&mut bytes, 0, samples).map_err(not_understood)?;
        self.send(bytes);
        Ok(())
    }

    /// That it can no longer be written to is noticed by whoever waits for the answer.
    fn send(&self, bytes: Vec<u8>) {
        let _ = self.asks.send(bytes);
    }

    /// The next frame. After an error this run of the helper is of no more use, but for
    /// [`VoicesError::Stopped`].
    pub fn wait(
        &mut self,
        patience: Duration,
        doing: &'static str,
        stop: Option<&Stop>,
    ) -> Result<Frame<Tell>, VoicesError> {
        let until = Instant::now() + patience;
        loop {
            let event = match stop {
                None => self.events.recv_timeout(until.saturating_duration_since(Instant::now())),
                Some(stop) => {
                    let nudge = self.nudge.clone();
                    let look = move || nudge.send(Event::Look).unwrap_or(());
                    let left = until.saturating_duration_since(Instant::now());
                    stop.during(look, || self.events.recv_timeout(left)).ok_or(VoicesError::Stopped)?
                }
            };
            match event {
                Ok(Event::Told(frame)) => return Ok(frame),
                Ok(Event::Look) => {}
                Ok(Event::Over(Err(error))) if !matches!(error, FrameError::Io(_)) => {
                    return Err(not_understood(error));
                }
                Ok(Event::Over(_)) | Err(RecvTimeoutError::Disconnected) => return Err(self.died()),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(VoicesError::Silent { doing, seconds: patience.as_secs() });
                }
            }
        }
    }

    /// Whether it is still there, as far as the system knows.
    pub fn is_there(&mut self) -> bool {
        self.child.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    fn died(&mut self) -> VoicesError {
        // Its output ends a moment before it does, and what it printed may still be on its way.
        let until = Instant::now() + Duration::from_secs(1);
        let mut status = None;
        while status.is_none() && Instant::now() < until {
            status = self.child.as_mut().and_then(|child| child.try_wait().ok().flatten());
            thread::sleep(Duration::from_millis(10));
        }
        let printed = self.printed.lock().unwrap_or_else(PoisonError::into_inner).join("\n");
        VoicesError::Died { how: described(status), printed }
    }

    /// Ends it now, whatever it is at.
    pub fn kill(mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            // A program that is stuck in a driver may take its time, or never go: not here.
            thread::spawn(move || child.wait());
        }
    }
}

/// Lets it end by itself, as it does when its input ends, and sees to it that it does.
fn see_out(mut child: Child) {
    for _ in 0..200 {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
}

impl Running {
    /// Comes back when it has gone, and with it what it had of the card's memory.
    pub fn end(mut self) {
        if let Some(child) = self.child.take() {
            // The thread that writes ends when nobody can ask any more, which closes the helper's input.
            self.asks = channel().0;
            see_out(child);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let Some(child) = self.child.take() else { return };
        self.asks = channel().0;
        thread::spawn(move || see_out(child));
    }
}

fn not_understood(error: FrameError) -> VoicesError {
    VoicesError::NotUnderstood(error.to_string())
}

fn described(status: Option<ExitStatus>) -> String {
    status.map_or_else(|| "it does not say how".to_string(), |status| status.to_string())
}
