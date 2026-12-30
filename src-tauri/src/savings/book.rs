//! A document as files: which of its chapters become one, and the sound of each.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use readaloud_core::kept::Keeping;
use readaloud_core::pace::Pace;
use readaloud_core::speech::{
    OwnWords, SpeechError, Speed, Stop, rest_of_paragraph, speak_among_unless_stopped,
};
use readaloud_export as export;
use readaloud_library as library;

use crate::opened::Opened;

/// Every player of files has a speed of its own, and slows down what was spoken fast badly.
pub const SPEED: Speed = Speed::NORMAL;
/// After this many sentences in a row that could not be spoken something is wrong with more than
/// a sentence. The player goes by the same number.
const FAILURES_IN_A_ROW: usize = 3;
/// What is in the file of a chapter in which, after all, nothing could be said.
const NOTHING_SAID_MS: usize = 1000;

pub struct Book {
    pub document: export::Document,
    /// The sentences of each of its chapters.
    chapters: Vec<Vec<Said>>,
}

struct Said {
    text: String,
    pause_after_ms: u32,
    /// The next one is in the same paragraph.
    goes_on: bool,
    /// With that pause.
    estimated_ms: u32,
}

impl Book {
    /// `title` is what the files are to be called by. A chapter without a word in it, such as one
    /// that is only a picture, does not become a file: it would have no sound.
    pub fn new(
        document: library::Document,
        title: String,
        author: Option<String>,
        own_words: &OwnWords,
    ) -> Self {
        let named: Vec<export::Chapter> = (document.chapters.iter())
            .map(|chapter| export::Chapter {
                title: chapter.title.clone(),
                manner: own_words.manner(&chapter.text),
                text: chapter.text.clone(),
            })
            .collect();
        let opened = Opened::new(document);
        let mut said: Vec<Vec<Said>> = named.iter().map(|_| Vec::new()).collect();
        for (line, length) in opened.lines().into_iter().zip(opened.lengths()) {
            if let Some(chapter) = said.get_mut(line.chapter) {
                chapter.push(Said {
                    text: line.text,
                    pause_after_ms: line.pause_after_ms,
                    goes_on: line.goes_on,
                    estimated_ms: length.estimated_ms,
                });
            }
        }
        let has_words =
            |chapter: &[Said]| chapter.iter().any(|said| said.text.contains(char::is_alphanumeric));
        let (chapters, said) = named.into_iter().zip(said).filter(|(_, said)| has_words(said)).unzip();
        Self { document: export::Document { title, author, chapters }, chapters: said }
    }

    /// How long each chapter is guessed to be, at normal speed.
    pub fn estimated_ms(&self) -> Vec<u64> {
        let length = |chapter: &Vec<Said>| chapter.iter().map(|said| u64::from(said.estimated_ms)).sum();
        self.chapters.iter().map(length).collect()
    }

    pub fn sound<'a>(&'a self, chapter: usize, speaker: &'a Speaker<'a>) -> Sound<'a> {
        let sentences = self.chapters.get(chapter).map_or(&[][..], Vec::as_slice);
        Sound { sentences, at: 0, speaker, failures: 0, silent: true }
    }
}

/// Speaks the sentences, and keeps count.
pub struct Speaker<'a> {
    engine: Keeping,
    voice: &'a str,
    stop: &'a Stop,
    /// How much of the document has been spoken since the start, by the guesses at its length.
    spoken_ms: Cell<u64>,
    /// How long that took, with the time in which somebody else was listened to.
    pace: RefCell<Pace>,
}

impl<'a> Speaker<'a> {
    pub fn new(engine: Keeping, voice: &'a str, stop: &'a Stop) -> Self {
        Self { engine, voice, stop, spoken_ms: Cell::new(0), pace: RefCell::default() }
    }

    pub fn spoken_ms(&self) -> u64 {
        self.spoken_ms.get()
    }

    pub fn time_for(&self, speech_ms: u64) -> Option<u64> {
        self.pace.borrow().time_for(speech_ms)
    }

    /// The sentence with the silence after it, of a paragraph that goes on with `next`. Nothing when it was
    /// given up.
    fn speak(&self, said: &Said, next: &[&str]) -> Result<Vec<f32>, SpeechError> {
        // What was spoken before and is only read says nothing about how fast it goes on.
        let is_kept = self.engine.has(&said.text, self.voice, SPEED);
        let begun = Instant::now();
        let (engine, voice) = (&self.engine, self.voice);
        let utterance = match speak_among_unless_stopped(engine, &said.text, next, voice, SPEED, self.stop) {
            Err(SpeechError::Stopped) => return Ok(Vec::new()),
            spoken => spoken?,
        };
        let estimated_ms = u64::from(said.estimated_ms);
        self.spoken_ms.set(self.spoken_ms.get() + estimated_ms);
        if !is_kept {
            let took_ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
            self.pace.borrow_mut().note(estimated_ms, took_ms);
        }
        let mut samples = utterance.samples;
        // As the player does: what has no sound is passed over, with its silence.
        if !samples.is_empty() {
            samples.resize(samples.len() + samples_in(SPEED.shorten(said.pause_after_ms) as usize), 0.0);
        }
        Ok(samples)
    }
}

/// The sound of one chapter, a sentence at a time. Once a stop is asked for it goes on with
/// nothing, until whoever takes it notices.
pub struct Sound<'a> {
    sentences: &'a [Said],
    /// The one that comes next.
    at: usize,
    speaker: &'a Speaker<'a>,
    failures: usize,
    /// Nothing has been heard of it yet.
    silent: bool,
}

impl Iterator for Sound<'_> {
    type Item = Result<Vec<f32>, SpeechError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.speaker.stop.is_asked() {
            return Some(Ok(Vec::new()));
        }
        let Some(said) = self.sentences.get(self.at) else {
            return std::mem::take(&mut self.silent).then(|| Ok(vec![0.0; samples_in(NOTHING_SAID_MS)]));
        };
        let next = rest_of_paragraph(self.sentences, self.at, |said| said.text.as_str(), |said| said.goes_on);
        self.at += 1;
        match self.speaker.speak(said, &next) {
            Ok(samples) => {
                self.failures = 0;
                self.silent &= samples.is_empty();
                Some(Ok(samples))
            }
            // It would be the same with every sentence after this one.
            Err(error @ SpeechError::Unavailable { .. }) => Some(Err(error)),
            Err(error) => {
                self.failures += 1;
                Some(if self.failures < FAILURES_IN_A_ROW { Ok(Vec::new()) } else { Err(error) })
            }
        }
    }
}

fn samples_in(ms: usize) -> usize {
    ms * export::SAMPLE_RATE as usize / 1000
}
