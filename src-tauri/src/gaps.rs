//! The silence between two sentences, found in the sound itself: in what the player gives the speakers, in
//! what a phone is given, and in what is written to a file. It is the same in all three.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use readaloud_core::kept::{Keeping, Kept};
use readaloud_core::levels::{Given, OnNews, sensible_threads};
use readaloud_core::speech::{
    OwnWords, Piece, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice, speak_unless_stopped,
};
use readaloud_library as library;
use readaloud_player::{Output, Player, Report, Silent, Status};

use crate::opened::Opened;
use crate::phones::pieces::Pieces;
use crate::savings::book::{Book, Speaker};
use crate::testing::{Folder, all_levels};

/// Only an app that is broken takes this long over anything.
const PATIENCE: Duration = Duration::from_secs(20);
const SAMPLE_RATE: u32 = 24_000;

/// Says every sentence as four seconds of a tone, in two halves, with the quiet around them that an
/// engine leaves.
#[derive(Default)]
struct Tone {
    /// How often it was asked for "Yes."
    yes: AtomicUsize,
}

impl SpeechEngine for Tone {
    fn id(&self) -> &str {
        "tone"
    }
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }
    fn voices(&self) -> &[Voice] {
        &[]
    }
    fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        speak_unless_stopped(self, text, voice, speed, &Stop::default())
    }
    fn begin<'a>(
        &'a self,
        text: &str,
        _voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        self.yes.fetch_add(usize::from(text == "Yes."), Ordering::SeqCst);
        let sound = |quiet_before, quiet_after| {
            let mut samples = vec![0.0; samples_in(speed.shorten(quiet_before))];
            samples.resize(samples.len() + samples_in(speed.shorten(2000)), 0.5);
            samples.resize(samples.len() + samples_in(speed.shorten(quiet_after)), 0.0);
            Utterance { samples, ..Utterance::nothing(SAMPLE_RATE) }
        };
        let halves = [
            Piece { utterance: sound(100, 0), rest_ms: Some(speed.shorten(2300)) },
            Piece { utterance: sound(0, 300), rest_ms: None },
        ];
        Ok(Box::new(Halves(halves.into_iter())))
    }
}

struct Halves(std::array::IntoIter<Piece, 2>);

impl Speaking for Halves {
    fn next(&mut self, _patience: Duration, _stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        Ok(self.0.next())
    }
}

/// Speakers a thousand times faster than others, that write down what they are given.
struct Recorder {
    silent: Silent,
    given: Arc<Mutex<Vec<f32>>>,
}

impl Output for Recorder {
    fn append(&mut self, samples: Vec<f32>, sample_rate: u32) {
        self.given.lock().unwrap().extend_from_slice(&samples);
        self.silent.append(samples, sample_rate);
    }
    fn waiting(&mut self) -> usize {
        self.silent.waiting()
    }
    fn position(&mut self) -> Duration {
        self.silent.position()
    }
    fn pause(&mut self) {
        self.silent.pause();
    }
    fn resume(&mut self) {
        self.silent.resume();
    }
    fn set_volume(&mut self, volume: f32) {
        self.silent.set_volume(volume);
    }
    fn clear(&mut self) {
        self.silent.clear();
    }
    fn healthy(&self) -> bool {
        true
    }
}

/// What was heard of a document, and how long each of its sentences was said to be.
struct Heard {
    samples: Vec<f32>,
    lengths_ms: Vec<u32>,
}

/// At the computer.
fn played(document: &library::Document, engine: Arc<dyn SpeechEngine>, voice: &str, speed: Speed) -> Heard {
    let opened = Opened::new(document.clone());
    let given = Arc::<Mutex<Vec<f32>>>::default();
    let lengths = Arc::new(Mutex::new(vec![0; opened.lines().len()]));
    let (tell, told) = channel();
    let (giving, noting) = (given.clone(), lengths.clone());
    let speakers = move || {
        let recorder = Recorder { silent: Silent::new(1000.0), given: giving.clone() };
        Ok(Box::new(recorder) as Box<dyn Output>)
    };
    let player = Player::start(speakers, voice.to_string(), move |report: Report<'_>| match report {
        Report::Status(_, Status::Playing(spoken)) => {
            noting.lock().unwrap()[spoken.sentence] = spoken.duration_ms;
        }
        Report::Status(_, Status::Finished) => drop(tell.send(())),
        _ => {}
    });
    player.set_engine(engine, voice.to_string());
    player.set_speed(speed);
    player.load(opened.lines(), 0);
    player.play(None);
    told.recv_timeout(PATIENCE).expect("it comes to the end");
    let (samples, lengths_ms) = (given.lock().unwrap().clone(), lengths.lock().unwrap().clone());
    Heard { samples, lengths_ms }
}

/// On a phone: every piece after the other.
fn listened(
    document: &library::Document,
    engine: Arc<dyn SpeechEngine>,
    voice: &str,
    kept: &Arc<Kept>,
    speed: Speed,
) -> Heard {
    let opened = Opened::new(document.clone());
    let voices = move || Some(engine.clone());
    let store = kept.clone();
    let pieces = Pieces::start(
        Box::new(voices),
        Box::new(move || store.clone()),
        Box::new(|_| String::new()),
        "salt".to_string(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    let mut heard = Heard { samples: Vec::new(), lengths_ms: Vec::new() };
    for outline in pieces.list(&opened, voice, speed) {
        let made = runtime
            .block_on(async { tokio::time::timeout(PATIENCE, pieces.piece(1, &outline.id)).await })
            .expect("it comes")
            .expect("there is such a piece");
        let samples = made.sound[44..].as_chunks::<2>().0;
        heard.samples.extend(samples.iter().map(|two| f32::from(i16::from_le_bytes(*two)) / 32_768.0));
        let times = made.times.as_ref().expect("it can be said");
        heard.lengths_ms.extend(times.sentences.iter().map(|said| said.duration_ms));
    }
    heard
}

/// In the files that are saved: every chapter after the other, as the encoder is given them.
fn saved(
    document: &library::Document,
    engine: Arc<dyn SpeechEngine>,
    voice: &str,
    kept: &Arc<Kept>,
) -> Heard {
    let book = Book::new(document.clone(), "T".to_string(), None, &OwnWords::default());
    let stop = Stop::default();
    let speaker = Speaker::new(Keeping::new(engine, kept.clone()), voice, &stop);
    let mut heard = Heard { samples: Vec::new(), lengths_ms: Vec::new() };
    for chapter in 0..book.document.chapters.len() {
        for sentence in book.sound(chapter, &speaker) {
            let samples = sentence.expect("it can be said");
            heard.lengths_ms.push((samples.len() * 1000 / SAMPLE_RATE as usize) as u32);
            heard.samples.extend(samples);
        }
    }
    heard
}

/// The silences between two sounds, in milliseconds.
fn gaps(samples: &[f32]) -> Vec<u32> {
    let sounds: Vec<usize> = (0..samples.len()).filter(|&at| samples[at] != 0.0).collect();
    let between = sounds.windows(2).map(|two| two[1] - two[0] - 1);
    between.filter(|&quiet| quiet > 0).map(|quiet| (quiet * 1000 / SAMPLE_RATE as usize) as u32).collect()
}

fn samples_in(ms: u32) -> usize {
    ms as usize * SAMPLE_RATE as usize / 1000
}

/// With everything in it that a gap goes by. "Yes." has another one after it each time.
fn document() -> library::Document {
    let chapter = |text: &str, headings: &[usize]| library::Chapter {
        title: None,
        text: text.to_string(),
        headings: headings.to_vec(),
        estimated_ms: 0,
    };
    let evening = "The Tea\n\nShe climbed. Yes.\n\nA boy came. Yes.\n\nThe Logbook\n\nYes. She wrote.";
    let chapters = vec![
        chapter(evening, &[0, 3]),
        // Only a picture.
        chapter("", &[]),
        chapter("The Sea\n\nIt was heavy. It rose.", &[0]),
        // The book has a name for it, and does not say it.
        chapter("It fell. Yes.", &[]),
    ];
    library::Document { id: 1, title: "T".to_string(), chapters, place: None }
}

const GAPS: [u32; 12] = [1100, 450, 900, 450, 1600, 1100, 450, 1600, 1100, 450, 1600, 450];

#[test]
fn between_two_sentences_it_is_as_quiet_at_the_computer_on_a_phone_and_in_a_saved_file() {
    let folder = Folder::new("gaps");
    let kept = Arc::new(Kept::open(&folder.path().join("speech"), 1 << 30));
    let (document, engine) = (document(), Arc::new(Tone::default()));
    let normal = Speed::NORMAL;
    let played = played(&document, engine.clone(), "v", normal);
    engine.yes.store(0, Ordering::SeqCst);
    let listened = listened(&document, engine.clone(), "v", &kept, normal);
    let saved = saved(&document, engine.clone(), "v", &kept);

    for (what, heard) in [("the computer", &played), ("a phone", &listened), ("a file", &saved)] {
        assert_eq!(gaps(&heard.samples), GAPS, "{what}");
        // The last sentence keeps the little quiet that every one has.
        assert_eq!(heard.samples.iter().rev().take_while(|sample| **sample == 0.0).count(), 7200, "{what}");
        assert_eq!(heard.lengths_ms, played.lengths_ms, "{what}");
    }
    assert_eq!(engine.yes.load(Ordering::SeqCst), 1, "whatever comes after it, it is spoken once and kept");
}

#[test]
fn at_twice_the_speed_every_gap_is_half_as_long() {
    let folder = Folder::new("gaps-fast");
    let kept = Arc::new(Kept::open(&folder.path().join("speech"), 1 << 30));
    let (document, engine) = (document(), Arc::new(Tone::default()));
    let twice = Speed::try_from(2.0).unwrap();
    assert_eq!(gaps(&played(&document, engine.clone(), "v", twice).samples), GAPS.map(|gap| gap / 2));
    assert_eq!(gaps(&listened(&document, engine, "v", &kept, twice).samples), GAPS.map(|gap| gap / 2));
}

/// How long it is quiet around the end of each sentence but the last, in milliseconds. A voice is never quite
/// silent: what it does between two sentences is under this, and so is the end of many a word, which counts
/// for the gap here.
fn quiet_between(heard: &Heard) -> Vec<u32> {
    let is_quiet = |sample: &&f32| sample.abs() < 0.014;
    let mut end = 0;
    let ends = heard.lengths_ms.iter().map(|ms| {
        end += samples_in(*ms);
        end.min(heard.samples.len())
    });
    let ends: Vec<usize> = ends.collect();
    let around = ends[..ends.len() - 1].iter().map(|&end| {
        let before = heard.samples[..end].iter().rev().take_while(is_quiet).count();
        let after = heard.samples[end..].iter().take_while(is_quiet).count();
        ((before + after) * 1000 / SAMPLE_RATE as usize) as u32
    });
    around.collect()
}

/// With the voices themselves, for what the made-up one takes for granted: that every engine leaves the
/// same quiet around what it says. Needs the voices of each set that is to be tried:
/// `READALOUD_MODELS=FOLDER READALOUD_ONNXRUNTIME=FILE cargo test --release -p readaloud-app --lib --
/// --ignored --nocapture the_voices_of_every_set`
#[test]
#[ignore = "needs the voices"]
fn the_voices_of_every_set_leave_the_same_gaps() {
    let from = |name: &str| std::path::PathBuf::from(std::env::var(name).expect(name));
    let (files, library) = (from("READALOUD_MODELS"), from("READALOUD_ONNXRUNTIME"));
    let (mut document, own_words) = (document(), Arc::default());
    // Long enough for a phone: a piece that is too short for one gets more quiet at its end.
    const LONG: &str = "It rose and it fell for as long as anybody could stand there and look at it, and nobody who \
         had ever stood there could say when it had begun, or whether it would be over before the spring.";
    let sea = &mut document.chapters[2].text;
    *sea = sea.replace("It rose.", LONG);
    let mut tried = 0;
    for level in all_levels() {
        let (threads, news) = (sensible_threads(), Arc::new(|_| {}) as OnNews);
        let given = Given { files: &files, library: &library, threads, own_words: &own_words, news: &news };
        let Ok(engine) = (level.open)(&given) else { continue };
        tried += 1;
        for speed in [Speed::NORMAL, Speed::try_from(2.0).unwrap()] {
            let folder = Folder::new("gaps-voices");
            let kept = Arc::new(Kept::open(&folder.path().join("speech"), 1 << 30));
            let voice = engine.voices()[0].id.clone();
            let mut all = vec![
                ("the computer", played(&document, engine.clone(), &voice, speed)),
                ("a phone", listened(&document, engine.clone(), &voice, &kept, speed)),
            ];
            if speed == Speed::NORMAL {
                all.push(("a file", saved(&document, engine.clone(), &voice, &kept)));
            }
            for (what, heard) in &all {
                let gaps = quiet_between(heard);
                println!("{} at {}x, {what}: {gaps:?}", level.id, speed.factor());
                for (gap, wanted) in gaps.iter().zip(GAPS.map(|gap| speed.shorten(gap))) {
                    assert!(gap.abs_diff(wanted) <= 100, "{} at {what}: {gaps:?}", level.id);
                }
            }
        }
    }
    assert!(tried > 0, "no voices in {}", files.display());
}

#[test]
fn a_guess_at_a_length_counts_the_silence_that_follows() {
    let document = document();
    let guess = |text: &str, gap: u32| readaloud_core::text::estimated_ms(text) + gap - 400;
    let opened = Opened::new(document.clone());
    let lengths: Vec<u32> = opened.lengths().map(|length| length.estimated_ms).collect();
    assert_eq!(lengths[..3], [guess("The Tea", 1100), guess("She climbed.", 450), guess("Yes.", 900)]);
    // The last one of a chapter has the silence before the next, and the last of all has none.
    assert_eq!(lengths[7], guess("She wrote.", 1600));
    assert_eq!(lengths[12], guess("Yes.", 400));

    // What the list says, the player, and the sheet for saving.
    let whole: u64 = lengths.iter().map(|ms| u64::from(*ms)).sum();
    let shown = opened.document(None, 0).unwrap();
    assert_eq!(shown.chapters.iter().map(|chapter| u64::from(chapter.estimated_ms)).sum::<u64>(), whole);
    let book = Book::new(document, "T".to_string(), None, &OwnWords::default());
    assert_eq!(book.estimated_ms().iter().sum::<u64>(), whole);
}
