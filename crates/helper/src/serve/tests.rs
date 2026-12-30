use std::io::{PipeReader, PipeWriter, pipe};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::Duration;

use super::*;
use crate::engine::Heard;
use crate::protocol::{Card, CardKind, EngineKind};

/// Speaks a tenth of a second for every letter, at Ming's rate, as loud as the recording is, and quieter
/// with every take. A text with "for ever" in it has no end.
struct Pretended;

impl Engine for Pretended {
    fn cards(&mut self) -> Result<Vec<Card>, EngineError> {
        let kind = CardKind::Separate;
        Ok(vec![Card { number: 0, name: "A Card".into(), kind, memory_mb: Some(4096), free_mb: Some(1) }])
    }

    fn open(&mut self, _: EngineKind, file: &Path, _: Option<u32>) -> Result<(), EngineError> {
        match file.ends_with("damaged.gguf") {
            true => Err(EngineError::new(Failure::FileWrong, "damaged")),
            false => Ok(()),
        }
    }

    fn speak(
        &mut self,
        voice: &Voice,
        text: &str,
        take: u32,
        heard: &mut Heard,
    ) -> Result<Ended, EngineError> {
        if text.contains("fails") {
            return Err(EngineError::new(Failure::Engine, "no memory"));
        }
        let loud = match voice {
            Voice::Recorded { recording, .. } => recording[0],
            Voice::BuiltIn(_) => 0.5,
        } / (take + 1) as f32;
        let mut letters = 0;
        while letters < text.len() || text.contains("for ever") {
            if !heard(&[loud; 4410], 44_100) {
                return Ok(Ended::BrokenOff);
            }
            letters += 1;
        }
        Ok(Ended::Said)
    }
}

struct Served {
    ask: Option<PipeWriter>,
    told: PipeReader,
    folder: PathBuf,
    ended: Receiver<bool>,
    serving: Option<JoinHandle<Result<(), FrameError>>>,
}

fn serving(name: &str, speaks: Speaks) -> Served {
    let folder = std::env::temp_dir().join(format!("readaloud-helper-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("there is a place for files");
    for file in ["ming.gguf", "damaged.gguf"] {
        std::fs::write(folder.join(file), b"GGUF and more").expect("a file is written");
    }
    std::fs::write(folder.join("page.html"), b"<html>").expect("a file is written");
    let (asked, ask) = pipe().expect("a pipe");
    let (told, tell) = pipe().expect("a pipe");
    let (end, ended) = channel();
    let inside = folder.clone();
    let serving = std::thread::spawn(move || {
        let name = speaks.is_some().then_some("pretended");
        serve(asked, tell, name, speaks, &inside, move |how| end.send(how.is_ok()).unwrap_or(()))
    });
    let mut served = Served { ask: Some(ask), told, folder, ended, serving: Some(serving) };
    assert!(matches!(served.told(), Tell::Hello { protocol: PROTOCOL, .. }));
    served
}

impl Served {
    fn ask(&mut self, ask: &Ask) {
        protocol::write(self.ask.as_mut().expect("it is open"), ask).expect("it is asked");
    }

    fn recording(&mut self, samples: &[f32]) {
        protocol::write_sound(self.ask.as_mut().expect("it is open"), 0, samples).expect("it is sent");
    }

    fn next(&mut self) -> Frame<Tell> {
        protocol::read(&mut self.told).expect("it is a frame").expect("there is one more")
    }

    fn told(&mut self) -> Tell {
        match self.next() {
            Frame::Message(tell) => tell,
            Frame::Sound { .. } => panic!("sound, and a message was expected"),
        }
    }

    /// What is told next that is no sound, and how much sound came before it.
    fn after_sound(&mut self) -> (Vec<f32>, Tell) {
        let mut sound = Vec::new();
        loop {
            match self.next() {
                Frame::Sound { samples, .. } => sound.extend(samples),
                Frame::Message(tell) => return (sound, tell),
            }
        }
    }

    fn open(&mut self, file: &str) -> Tell {
        self.ask(&Ask::Open { engine: EngineKind::Ming, file: file.into(), card: Some(0) });
        assert_eq!(self.told(), Tell::GettingReady { step: Step::Loading });
        self.told()
    }

    fn ready(&mut self) {
        assert_eq!(self.open("ming.gguf"), Tell::Open);
        self.ask(&Ask::Voice { name: "George".into(), from: recorded("Good evening.") });
        self.recording(&[0.25; 2400]);
        assert_eq!(self.told(), Tell::GettingReady { step: Step::Preparing });
        assert_eq!(self.told(), Tell::Voice { name: "George".into() });
    }

    fn speak(&mut self, id: u32, pieces: &[&str]) {
        let pieces = pieces.iter().map(ToString::to_string).collect();
        self.ask(&Ask::Speak { id, voice: "George".into(), pieces, take: 0 });
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.ask = None;
        let ended = self.ended.recv_timeout(Duration::from_secs(20));
        // What it still has to say is read, as the app does: a pipe holds 4 KB on Windows, and it would
        // wait for ever to be rid of the rest.
        while let Ok(Some(_)) = protocol::read::<Tell>(&mut self.told) {}
        let served = self.serving.take().map(JoinHandle::join);
        std::fs::remove_dir_all(&self.folder).unwrap_or(());
        if !std::thread::panicking() {
            assert_eq!(ended, Ok(true), "the end of the input is told of");
            assert!(matches!(served, Some(Ok(Ok(())))), "it ends with its input: {served:?}");
        }
    }
}

fn recorded(words: &str) -> VoiceFrom {
    VoiceFrom::Recording { words: words.into() }
}

fn failed(tell: Tell) -> (Option<u32>, Failure) {
    match tell {
        Tell::Failed { id, failure, .. } => (id, failure),
        other => panic!("it did not fail: {other:?}"),
    }
}

#[test]
fn it_tells_of_the_cards() {
    let mut served = serving("cards", Some(Ok(Box::new(Pretended))));
    served.ask(&Ask::Cards);
    let Tell::Cards { cards } = served.told() else { panic!("no cards") };
    assert_eq!(cards[0].name, "A Card");
}

#[test]
fn every_piece_says_where_it_begins_and_how_long_it_is() {
    let mut served = serving("pieces", Some(Ok(Box::new(Pretended))));
    served.ready();
    served.speak(1, &["Ten little", "...", "Five."]);
    let mut lengths = Vec::new();
    for piece in 0..3 {
        assert_eq!(served.told(), Tell::Piece { id: 1, piece });
        let (sound, end) = served.after_sound();
        assert_eq!(end, Tell::PieceEnd { id: 1, piece, samples: sound.len() as u64 });
        assert!(sound.iter().skip(100).rev().skip(100).all(|sample| (sample - 0.25).abs() < 0.001));
        lengths.push(sound.len());
    }
    // A tenth of a second for each letter, at the rate that the app plays. Marks alone are not said.
    assert_eq!(lengths, [24_000, 0, 12_000]);
    assert_eq!(served.told(), Tell::Said { id: 1 });
}

#[test]
fn a_built_in_voice_has_no_recording_and_a_piece_can_be_said_in_another_take() {
    let mut served = serving("takes", Some(Ok(Box::new(Pretended))));
    assert_eq!(served.open("ming.gguf"), Tell::Open);
    let from = VoiceFrom::BuiltIn { voice: "UK_George".into() };
    served.ask(&Ask::Voice { name: "George".into(), from });
    assert_eq!(served.told(), Tell::GettingReady { step: Step::Preparing });
    assert_eq!(served.told(), Tell::Voice { name: "George".into() });
    for (id, take, loud) in [(1, 0, 0.5), (2, 1, 0.25), (3, 0, 0.5)] {
        served.ask(&Ask::Speak { id, voice: "George".into(), pieces: vec!["Ten little".into()], take });
        assert_eq!(served.told(), Tell::Piece { id, piece: 0 });
        let sound = served.after_sound().0;
        assert_eq!(sound.len(), 24_000);
        assert!((sound[12_000] - loud).abs() < 0.001, "take {take}: {}", sound[12_000]);
        assert_eq!(served.told(), Tell::Said { id });
    }
}

#[test]
fn it_stops_in_the_middle_and_speaks_again() {
    let mut served = serving("stop", Some(Ok(Box::new(Pretended))));
    served.ready();
    for id in [1, 3] {
        served.speak(id, &["It goes on for ever", "and this is never said"]);
        assert_eq!(served.told(), Tell::Piece { id, piece: 0 });
        assert!(matches!(served.next(), Frame::Sound { .. }));
        served.ask(&Ask::Stop { id });
        assert_eq!(served.after_sound().1, Tell::Stopped { id });
        served.speak(id + 1, &["Yes"]);
        assert_eq!(served.told(), Tell::Piece { id: id + 1, piece: 0 });
        assert_eq!(served.after_sound().0.len(), 7200);
        assert_eq!(served.told(), Tell::Said { id: id + 1 });
    }
    // What was asked for and not begun is not begun either.
    served.speak(5, &["It goes on for ever"]);
    assert_eq!(served.told(), Tell::Piece { id: 5, piece: 0 });
    served.speak(6, &["nor this"]);
    served.ask(&Ask::Stop { id: 6 });
    assert_eq!(served.after_sound().1, Tell::Stopped { id: 5 });
    assert_eq!(served.told(), Tell::Stopped { id: 6 });
}

#[test]
fn a_file_that_is_missing_wrong_or_somewhere_else_is_refused_and_it_goes_on() {
    let mut served = serving("files", Some(Ok(Box::new(Pretended))));
    for (file, failure) in [
        ("nothing.gguf", Failure::FileMissing),
        ("page.html", Failure::FileWrong),
        ("damaged.gguf", Failure::FileWrong),
        ("../ming.gguf", Failure::Asked),
        ("/etc/hostname", Failure::Asked),
        ("folder/ming.gguf", Failure::Asked),
        ("", Failure::Asked),
    ] {
        assert_eq!(failed(served.open(file)), (None, failure), "{file}");
        served.speak(1, &["Hello"]);
        assert_eq!(failed(served.told()), (Some(1), Failure::Asked), "nothing is open after {file}");
    }
    served.ready();
}

#[test]
fn what_makes_no_sense_is_answered_and_it_goes_on() {
    let mut served = serving("asked", Some(Ok(Box::new(Pretended))));
    served.ask(&Ask::Voice { name: "George".into(), from: recorded("Good evening.") });
    served.recording(&[0.25; 10]);
    assert_eq!(served.told(), Tell::GettingReady { step: Step::Preparing });
    assert_eq!(failed(served.told()), (None, Failure::Asked), "a voice before a file");

    served.ready();
    served.ask(&Ask::Voice { name: "Nobody".into(), from: recorded(" ") });
    served.recording(&[]);
    assert_eq!(served.told(), Tell::GettingReady { step: Step::Preparing });
    assert_eq!(failed(served.told()), (None, Failure::Asked), "a voice with nothing in it");
    served.recording(&[0.5]);
    assert_eq!(failed(served.told()), (None, Failure::Asked), "a recording of nobody");
    served.ask(&Ask::Speak { id: 1, voice: "Nobody".into(), pieces: vec!["Hello".into()], take: 0 });
    assert_eq!(failed(served.told()), (Some(1), Failure::Asked), "a voice that there is not");
    served.speak(2, &[&"long ".repeat(2000)]);
    assert_eq!(failed(served.told()), (Some(2), Failure::Asked), "a piece without end");

    served.speak(3, &["This fails"]);
    assert_eq!(served.told(), Tell::Piece { id: 3, piece: 0 });
    assert_eq!(failed(served.told()), (Some(3), Failure::Engine));
    served.speak(4, &["Yes"]);
    assert_eq!(served.told(), Tell::Piece { id: 4, piece: 0 });
}

#[test]
fn without_an_engine_it_says_so_to_everything() {
    let broken = || Some(Err(EngineError::new(Failure::NoEngine, "no library")));
    for (name, speaks) in [("without", None), ("broken", broken())] {
        let mut served = serving(name, speaks);
        served.ask(&Ask::Cards);
        assert_eq!(failed(served.told()), (None, Failure::NoEngine));
        assert_eq!(failed(served.open("ming.gguf")), (None, Failure::NoEngine));
    }
}

#[test]
fn an_app_that_makes_no_sense_is_taken_for_gone() {
    let (asked, mut ask) = pipe().expect("a pipe");
    let (end, ended) = channel();
    ask.write_all(b"GET / HTTP/1.1\r\n\r\n").expect("it is written");
    let done = serve(asked, Vec::new(), None, None, Path::new("."), move |how| {
        end.send(matches!(how, Err(FrameError::NotOurs))).unwrap_or(());
    });
    assert!(done.is_ok());
    assert_eq!(ended.recv(), Ok(true));
}
