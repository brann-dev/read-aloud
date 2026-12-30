//! Speech that was made once and is kept on disk, so that hearing it again costs nothing.
//!
//! [`Kept`] is a folder with one file for each sentence, under a name made from what decides
//! how the sentence sounds: its text, the voice, the speed and the engine's version. It has a
//! limit, and what was used longest ago goes first. [`Keeping`] is a speech engine in front of
//! another one that looks there before it speaks: whoever has an engine can have this instead.
//!
//! Losing any of it loses nothing but time. A file that cannot be read is as good as none, and
//! one that cannot be written is not.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::pace::Pace;
use crate::speech::{
    Piece, Speaking, SpeechEngine, SpeechError, Speed, Stop, Utterance, Voice, Whole, WordTiming,
};
use crate::wav::FULL_SCALE;

/// What a sentence's file is found by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key([u8; 32]);

impl Key {
    /// `engine` is a [`SpeechEngine::id`]. The app's own version counts as a part of it: what is
    /// done to the sound after the model has spoken is in no id, and may be another next time.
    /// `manner` is what [`SpeechEngine::manner`] says of the text.
    pub fn new(engine: &str, voice: &str, speed: Speed, text: &str, manner: &str) -> Self {
        let mut hash = Sha256::new();
        for part in [env!("CARGO_PKG_VERSION"), engine, voice, &speed.to_string(), text, manner] {
            // With its length, so that no two rows of parts are the same bytes.
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        Self(hash.finalize().into())
    }

    fn file_name(self) -> String {
        let mut name = String::with_capacity(2 * self.0.len() + ENDING.len());
        for byte in self.0 {
            // Writing to a string cannot fail.
            let _ = write!(name, "{byte:02x}");
        }
        name + ENDING
    }

    fn of_file(name: &OsStr) -> Option<Self> {
        let name = name.to_str()?.strip_suffix(ENDING)?;
        let mut bytes = [0; 32];
        if name.len() != 2 * bytes.len() || !name.is_ascii() {
            return None;
        }
        for (at, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(name.get(2 * at..2 * at + 2)?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

const ENDING: &str = ".speech";
/// The ending while a file is being written: it gets its own when it is whole.
const UNFINISHED: &str = ".speech-new";
/// How a file begins. Another number for another form of it.
const MAGIC: &[u8; 8] = b"spoken 1";

/// What stands in a file before the samples.
#[derive(Serialize, Deserialize)]
struct About {
    sample_rate: u32,
    /// Start and end in the text, start and end in the audio.
    words: Vec<(usize, usize, u32, u32)>,
    skipped: Vec<String>,
}

/// The folder of sentences. Nobody else writes into it, but it may be emptied at any time.
#[derive(Debug)]
pub struct Kept {
    folder: PathBuf,
    limit: u64,
    files: Mutex<Files>,
}

/// What is in the folder, in the order it was last used.
#[derive(Debug, Default)]
struct Files {
    bytes: u64,
    turn: u64,
    by_key: HashMap<Key, (u64, u64)>,
    by_turn: BTreeMap<u64, Key>,
}

impl Files {
    fn put(&mut self, key: Key, bytes: u64) {
        self.take(key);
        self.turn += 1;
        self.bytes += bytes;
        self.by_key.insert(key, (bytes, self.turn));
        self.by_turn.insert(self.turn, key);
    }

    fn take(&mut self, key: Key) -> Option<u64> {
        let (bytes, turn) = self.by_key.remove(&key)?;
        self.by_turn.remove(&turn);
        self.bytes -= bytes;
        Some(bytes)
    }

    fn oldest(&self) -> Option<Key> {
        self.by_turn.values().next().copied()
    }
}

impl Kept {
    /// Looks through the folder. `limit` is how many bytes may be in it. One that is not there,
    /// or cannot be read, is empty.
    pub fn open(folder: &Path, limit: u64) -> Self {
        let mut found: Vec<(SystemTime, Key, u64)> = Vec::new();
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if let Some(key) = Key::of_file(&name) {
                if let Ok(about) = entry.metadata() {
                    found.push((about.modified().unwrap_or(SystemTime::UNIX_EPOCH), key, about.len()));
                }
            } else if name.to_string_lossy().ends_with(UNFINISHED) {
                // The app ended in the middle of it. Nothing depends on its going.
                let _ = fs::remove_file(entry.path());
            }
        }
        found.sort_unstable_by_key(|(used, key, _)| (*used, key.0));
        let mut files = Files::default();
        for (_, key, bytes) in found {
            files.put(key, bytes);
        }
        let kept = Self { folder: folder.to_path_buf(), limit, files: Mutex::new(files) };
        kept.make_room(&mut kept.files());
        kept
    }

    pub fn get(&self, key: Key) -> Option<Utterance> {
        let mut files = self.files();
        let (bytes, _) = *files.by_key.get(&key)?;
        let path = self.folder.join(key.file_name());
        let read = fs::read(&path).ok().and_then(|file| from_bytes(&file));
        if read.is_some() {
            files.put(key, bytes);
            // For the next start, which goes by the files' times.
            let _ = File::options()
                .append(true)
                .open(&path)
                .and_then(|file| file.set_modified(SystemTime::now()));
        } else {
            files.take(key);
            let _ = fs::remove_file(&path);
        }
        read
    }

    /// Whether it was there when last looked at: without reading it, and without a promise.
    pub fn has(&self, key: Key) -> bool {
        self.files().by_key.contains_key(&key)
    }

    /// Keeps a sentence, and lets go of what was used longest ago until there is room for it.
    pub fn put(&self, key: Key, utterance: &Utterance) -> std::io::Result<()> {
        let bytes = to_bytes(utterance)?;
        let mut files = self.files();
        fs::create_dir_all(&self.folder)?;
        let path = self.folder.join(key.file_name());
        let unfinished = path.with_extension(&UNFINISHED[1..]);
        let written = File::create(&unfinished)
            .and_then(|mut file| file.write_all(&bytes))
            .and_then(|()| fs::rename(&unfinished, &path));
        if let Err(error) = written {
            let _ = fs::remove_file(&unfinished);
            return Err(error);
        }
        files.put(key, bytes.len() as u64);
        self.make_room(&mut files);
        Ok(())
    }

    /// How many bytes are kept.
    pub fn bytes(&self) -> u64 {
        self.files().bytes
    }

    fn make_room(&self, files: &mut Files) {
        while files.bytes > self.limit
            && let Some(key) = files.oldest()
        {
            files.take(key);
            // One that cannot be removed is found again at the next start.
            let _ = fs::remove_file(self.folder.join(key.file_name()));
        }
    }

    fn files(&self) -> MutexGuard<'_, Files> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn to_bytes(utterance: &Utterance) -> std::io::Result<Vec<u8>> {
    let about = About {
        sample_rate: utterance.sample_rate,
        words: (utterance.words.iter())
            .map(|word| (word.text.start, word.text.end, word.start_ms, word.end_ms))
            .collect(),
        skipped: utterance.skipped.clone(),
    };
    let about = serde_json::to_vec(&about)?;
    let length = u32::try_from(about.len()).map_err(std::io::Error::other)?;
    let mut bytes = Vec::with_capacity(MAGIC.len() + 4 + about.len() + 2 * utterance.samples.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(&about);
    for sample in &utterance.samples {
        let sample = (sample.clamp(-1.0, 1.0) * FULL_SCALE).round() as i16;
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(bytes)
}

/// `None` for anything that is not a whole file of this form.
fn from_bytes(bytes: &[u8]) -> Option<Utterance> {
    let rest = bytes.strip_prefix(MAGIC)?;
    let (length, rest) = rest.split_first_chunk::<4>()?;
    let (about, samples) = rest.split_at_checked(usize::try_from(u32::from_le_bytes(*length)).ok()?)?;
    let About { sample_rate, words, skipped } = serde_json::from_slice(about).ok()?;
    let (samples, []) = samples.as_chunks::<2>() else { return None };
    Some(Utterance {
        samples: samples.iter().map(|two| f32::from(i16::from_le_bytes(*two)) / FULL_SCALE).collect(),
        sample_rate,
        words: (words.into_iter())
            .map(|(start, end, start_ms, end_ms)| WordTiming { text: start..end, start_ms, end_ms })
            .collect(),
        skipped,
    })
}

/// A speech engine that says nothing twice.
pub struct Keeping {
    engine: Arc<dyn SpeechEngine>,
    kept: Arc<Kept>,
}

impl Keeping {
    pub fn new(engine: Arc<dyn SpeechEngine>, kept: Arc<Kept>) -> Self {
        Self { engine, kept }
    }

    /// What this sentence is kept under, as it would be said now.
    pub fn key(&self, text: &str, voice: &str, speed: Speed) -> Key {
        Key::new(self.engine.id(), voice, speed, text, &self.engine.manner(text))
    }

    /// Whether it is kept, without reading it and without a promise.
    pub fn has(&self, text: &str, voice: &str, speed: Speed) -> bool {
        self.kept.has(self.key(text, voice, speed))
    }
}

impl SpeechEngine for Keeping {
    fn id(&self) -> &str {
        self.engine.id()
    }

    fn sample_rate(&self) -> u32 {
        self.engine.sample_rate()
    }

    fn voices(&self) -> &[Voice] {
        self.engine.voices()
    }

    fn speak(&self, text: &str, voice: &str, speed: Speed) -> Result<Utterance, SpeechError> {
        let key = self.key(text, voice, speed);
        if let Some(utterance) = self.kept.get(key) {
            return Ok(utterance);
        }
        let utterance = self.engine.speak(text, voice, speed)?;
        // Meanwhile somebody may have said that a word in it is said otherwise.
        if self.key(text, voice, speed) == key {
            // A full disk is no reason not to say it.
            let _ = self.kept.put(key, &utterance);
        }
        Ok(utterance)
    }

    fn begin<'a>(
        &'a self,
        text: &str,
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        self.begin_among(text, &[], voice, speed)
    }

    fn begin_among<'a>(
        &'a self,
        text: &str,
        next: &[&str],
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        let key = self.key(text, voice, speed);
        if let Some(utterance) = self.kept.get(key) {
            return Ok(Box::new(Whole(Some(utterance))));
        }
        // What is here already need not be made together with this one.
        let is_here = |next: &&str| self.has(next, voice, speed);
        let next = &next[..next.iter().position(is_here).unwrap_or(next.len())];
        let speaking = self.engine.begin_among(text, next, voice, speed)?;
        let said = Some(Utterance::nothing(self.engine.sample_rate()));
        let (text, voice) = (text.to_string(), voice.to_string());
        let is_still_so = move || self.key(&text, &voice, speed) == key;
        Ok(Box::new(Noted { speaking, kept: &self.kept, key, is_still_so: Box::new(is_still_so), said }))
    }

    fn get_ready(&self, voice: &str, stop: &Stop) -> Result<(), SpeechError> {
        self.engine.get_ready(voice, stop)
    }

    fn is_at_rest(&self) -> bool {
        self.engine.is_at_rest()
    }

    fn pace(&self) -> Option<Pace> {
        self.engine.pace()
    }

    fn manner(&self, text: &str) -> String {
        self.engine.manner(text)
    }

    fn work_at(&self, speed: Speed) -> f64 {
        self.engine.work_at(speed)
    }

    /// Not kept: it is the way of saying it that is being tried.
    fn speak_spelled(&self, said: &str, voice: &str) -> Result<Utterance, SpeechError> {
        self.engine.speak_spelled(said, voice)
    }
}

/// A sentence that is kept when all of it has been said, if it is then what
/// [`SpeechEngine::speak`] would have given. One that was cut because somebody waited for it is
/// not: whoever hears it the next time may have no hurry.
struct Noted<'a> {
    speaking: Box<dyn Speaking + 'a>,
    kept: &'a Kept,
    key: Key,
    /// Whether it would be said in the same way now. Its turn may have come long after it was
    /// asked for.
    is_still_so: Box<dyn Fn() -> bool + Send + 'a>,
    /// What was said so far. `None` once it is not to be kept.
    said: Option<Utterance>,
}

impl Speaking for Noted<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        let piece = self.speaking.next(patience, stop)?;
        if let (Some(piece), Some(mut said)) = (&piece, self.said.take()) {
            let is_first = said.samples.is_empty();
            said.append(piece.utterance.clone());
            let is_last = piece.rest_ms.is_none();
            let was_cut_in_a_hurry = patience < Duration::MAX && !(is_first && is_last);
            if is_last && !was_cut_in_a_hurry && (self.is_still_so)() {
                // A full disk is no reason not to say it.
                let _ = self.kept.put(self.key, &said);
            } else if !is_last && !was_cut_in_a_hurry {
                self.said = Some(said);
            }
        }
        Ok(piece)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// A folder for one test, removed at its end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("readaloud-kept-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn names(&self) -> usize {
            fs::read_dir(&self.0).map_or(0, Iterator::count)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn key(text: &str) -> Key {
        Key::new("fake", "v", Speed::NORMAL, text, "")
    }

    /// A thousand samples: 2000 bytes, and less than 100 about them.
    fn utterance() -> Utterance {
        Utterance {
            samples: (0..1000_i16).map(|n| f32::from(n) / FULL_SCALE).collect(),
            sample_rate: 24_000,
            words: vec![WordTiming { text: 2..5, start_ms: 10, end_ms: 30 }],
            skipped: vec!["Xyzzy".to_string()],
        }
    }

    const LARGE: u64 = 1_000_000;

    #[test]
    fn what_is_kept_is_there_at_the_next_start_sample_for_sample() {
        let folder = Folder::new("round");
        let kept = Kept::open(&folder.0, LARGE);
        assert_eq!(kept.get(key("One.")), None);
        kept.put(key("One."), &utterance()).unwrap();
        assert_eq!(kept.get(key("One.")), Some(utterance()));
        assert_eq!(kept.get(key("Two.")), None);

        let kept = Kept::open(&folder.0, LARGE);
        assert!(kept.has(key("One.")) && !kept.has(key("Two.")));
        assert_eq!(kept.get(key("One.")), Some(utterance()));
        assert_eq!(folder.names(), 1);
    }

    #[test]
    fn whatever_changes_the_sound_changes_the_key() {
        let fast = Speed::try_from(2.0).unwrap();
        let keys = [
            Key::new("kokoro", "af_heart", Speed::NORMAL, "One.", ""),
            Key::new("kokoro-2", "af_heart", Speed::NORMAL, "One.", ""),
            Key::new("kokoro", "bf_emma", Speed::NORMAL, "One.", ""),
            Key::new("kokoro", "af_heart", fast, "One.", ""),
            Key::new("kokoro", "af_heart", Speed::NORMAL, "Two.", ""),
            Key::new("kokoro", "af_heart", Speed::NORMAL, "One.", "One\twun\n"),
            // The same letters in a row, and not the same parts.
            Key::new("kokor", "oaf_heart", Speed::NORMAL, "One.", ""),
        ];
        for (at, one) in keys.iter().enumerate() {
            assert!(!keys[..at].contains(one), "{at}");
            assert_eq!(Key::of_file(OsStr::new(&one.file_name())), Some(*one));
        }
        assert_eq!(keys[0], Key::new("kokoro", "af_heart", Speed::NORMAL, "One.", ""));
    }

    #[test]
    fn what_was_used_longest_ago_goes_when_there_is_no_more_room() {
        let folder = Folder::new("bound");
        let size = to_bytes(&utterance()).unwrap().len() as u64;
        let kept = Kept::open(&folder.0, 3 * size);
        for text in ["one", "two", "three"] {
            kept.put(key(text), &utterance()).unwrap();
        }
        assert!(kept.get(key("one")).is_some());
        kept.put(key("four"), &utterance()).unwrap();
        assert_eq!(
            ["one", "two", "three", "four"].map(|text| kept.has(key(text))),
            [true, false, true, true]
        );
        assert_eq!((kept.bytes(), folder.names()), (3 * size, 3));

        // The same sentence once more takes no more room.
        kept.put(key("four"), &utterance()).unwrap();
        assert_eq!((kept.bytes(), folder.names()), (3 * size, 3));
    }

    #[test]
    fn the_order_and_the_limit_hold_at_the_next_start() {
        let folder = Folder::new("order");
        let size = to_bytes(&utterance()).unwrap().len() as u64;
        let kept = Kept::open(&folder.0, LARGE);
        // By hand, and not by waiting until the clock has moved.
        let long_ago = |text: &str, hours: u64| {
            kept.put(key(text), &utterance()).unwrap();
            let file = File::options().append(true).open(folder.0.join(key(text).file_name())).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(3600 * hours)).unwrap();
        };
        long_ago("one", 1);
        long_ago("three", 3);
        long_ago("two", 2);
        assert!(kept.get(key("three")).is_some(), "it is the last that was used now");
        let kept = Kept::open(&folder.0, 2 * size);
        assert_eq!(["one", "two", "three"].map(|text| kept.has(key(text))), [true, false, true]);
        assert_eq!(folder.names(), 2);
    }

    #[test]
    fn a_file_that_is_not_whole_or_has_gone_is_as_good_as_none() {
        let folder = Folder::new("broken");
        let kept = Kept::open(&folder.0, LARGE);
        let whole = to_bytes(&utterance()).unwrap();
        for broken in [&whole[..0], &whole[..10], &whole[..20], &whole[..whole.len() - 1], b"something else"]
        {
            kept.put(key("One."), &utterance()).unwrap();
            fs::write(folder.0.join(key("One.").file_name()), broken).unwrap();
            assert_eq!(kept.get(key("One.")), None, "{} bytes", broken.len());
            assert_eq!((kept.has(key("One.")), kept.bytes(), folder.names()), (false, 0, 0));
        }
        kept.put(key("One."), &utterance()).unwrap();
        fs::remove_dir_all(&folder.0).unwrap();
        assert_eq!(kept.get(key("One.")), None);
        kept.put(key("One."), &utterance()).unwrap();
        assert!(kept.get(key("One.")).is_some(), "the folder is made again");
    }

    #[test]
    fn files_that_are_not_ours_are_left_alone_and_what_was_cut_off_is_cleared_away() {
        let folder = Folder::new("others");
        fs::create_dir_all(&folder.0).unwrap();
        for name in ["notes.txt", "abc.speech", "0123.speech-new"] {
            fs::write(folder.0.join(name), "x").unwrap();
        }
        let kept = Kept::open(&folder.0, 0);
        assert_eq!(kept.bytes(), 0);
        assert!(folder.0.join("notes.txt").exists() && folder.0.join("abc.speech").exists());
        assert!(!folder.0.join("0123.speech-new").exists());
    }

    #[derive(Default)]
    struct Fake {
        spoken: AtomicUsize,
        /// How "One." is said. While it speaks, it is told `next`.
        manner: Mutex<String>,
        next: Mutex<Option<String>>,
    }

    impl Fake {
        fn hear_of_another_manner(&self) {
            if let Some(next) = self.next.lock().unwrap().take() {
                *self.manner.lock().unwrap() = next;
            }
        }
    }

    impl SpeechEngine for Fake {
        fn id(&self) -> &str {
            "fake"
        }
        fn sample_rate(&self) -> u32 {
            24_000
        }
        fn voices(&self) -> &[Voice] {
            &[]
        }
        fn speak(&self, text: &str, voice: &str, _speed: Speed) -> Result<Utterance, SpeechError> {
            self.spoken.fetch_add(1, Ordering::SeqCst);
            self.hear_of_another_manner();
            if text == "fail" { Err(SpeechError::UnknownVoice(voice.to_string())) } else { Ok(utterance()) }
        }
        fn begin<'a>(
            &'a self,
            text: &str,
            _voice: &str,
            _speed: Speed,
        ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
            self.spoken.fetch_add(1, Ordering::SeqCst);
            self.hear_of_another_manner();
            Ok(Box::new(ThreeTimes { left: 3, breaks: text == "break" }))
        }
        fn manner(&self, text: &str) -> String {
            if text == "One." { self.manner.lock().unwrap().clone() } else { String::new() }
        }
    }

    const ENOUGH: Duration = Duration::from_secs(60);

    /// Says the same three times over, in one piece when there is just time enough. A text that
    /// breaks fails in the last piece.
    struct ThreeTimes {
        left: u32,
        breaks: bool,
    }

    impl Speaking for ThreeTimes {
        fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
            if stop.is_asked() {
                return Err(SpeechError::Stopped);
            }
            if self.breaks && self.left == 1 {
                return Err(SpeechError::Model("made to".to_string()));
            }
            let now = match patience {
                ENOUGH => self.left,
                // It is too long to be said at once, as an endless sentence is.
                Duration::MAX => self.left.min(2),
                _ => self.left.min(1),
            };
            self.left -= now;
            let mut said = Utterance::nothing(24_000);
            (0..now).for_each(|_| said.append(utterance()));
            Ok((now > 0).then(|| Piece { utterance: said, rest_ms: (self.left > 0).then_some(1000) }))
        }
    }

    #[test]
    fn an_engine_that_keeps_speaks_a_sentence_once_for_every_voice_and_speed() {
        let folder = Folder::new("engine");
        let fake = Arc::new(Fake::default());
        let engine = Keeping::new(fake.clone(), Arc::new(Kept::open(&folder.0, LARGE)));
        let fast = Speed::try_from(1.5).unwrap();
        for _ in 0..3 {
            for (voice, speed) in [("a", Speed::NORMAL), ("b", Speed::NORMAL), ("a", fast)] {
                assert_eq!(engine.speak("One.", voice, speed).unwrap(), utterance());
            }
        }
        assert_eq!(fake.spoken.load(Ordering::SeqCst), 3);
        for _ in 0..2 {
            assert!(engine.speak("fail", "a", Speed::NORMAL).is_err());
        }
        assert_eq!(fake.spoken.load(Ordering::SeqCst), 5, "a failure is not kept");
    }

    #[test]
    fn a_sentence_is_spoken_again_when_a_word_in_it_is_said_otherwise() {
        let folder = Folder::new("manner");
        let fake = Arc::new(Fake::default());
        let engine = Keeping::new(fake.clone(), Arc::new(Kept::open(&folder.0, LARGE)));
        let say = |text: &str| {
            let before = fake.spoken.load(Ordering::SeqCst);
            engine.speak(text, "a", Speed::NORMAL).unwrap();
            fake.spoken.load(Ordering::SeqCst) > before
        };
        assert!(say("One.") && say("Two."));
        *fake.manner.lock().unwrap() = "wun".to_string();
        assert!(say("One."), "what is kept has the old sounds");
        assert!(!say("One.") && !say("Two."), "and nothing else is spoken again");
        *fake.manner.lock().unwrap() = String::new();
        assert!(!say("One."), "that is still there");
    }

    #[test]
    fn what_was_said_in_a_manner_that_changed_meanwhile_is_not_kept() {
        let folder = Folder::new("meanwhile");
        let kept = Arc::new(Kept::open(&folder.0, LARGE));
        let fake = Arc::new(Fake::default());
        let engine = Keeping::new(fake.clone(), kept.clone());
        *fake.next.lock().unwrap() = Some("wun".to_string());
        engine.speak("One.", "a", Speed::NORMAL).unwrap();
        assert_eq!(kept.bytes(), 0);
        *fake.next.lock().unwrap() = Some("won".to_string());
        assert_eq!(hear(&engine, "One.", ENOUGH, 9), [3000]);
        assert_eq!(kept.bytes(), 0);
        assert_eq!(hear(&engine, "One.", ENOUGH, 9), [3000]);
        assert!(engine.has("One.", "a", Speed::NORMAL));
    }

    /// Says "One." in pieces of which each may take so long, and stops after so many.
    fn hear(engine: &Keeping, text: &str, patience: Duration, pieces: usize) -> Vec<usize> {
        let mut speaking = engine.begin(text, "a", Speed::NORMAL).unwrap();
        let mut next = || speaking.next(patience, &Stop::default()).ok().flatten();
        (0..pieces).map_while(|_| next()).map(|piece| piece.utterance.samples.len()).collect()
    }

    #[test]
    fn a_sentence_that_came_in_pieces_is_kept_only_whole_and_as_it_is_without_a_hurry() {
        let folder = Folder::new("pieces");
        let kept = Arc::new(Kept::open(&folder.0, LARGE));
        let engine = Keeping::new(Arc::new(Fake::default()), kept.clone());
        let short = Duration::from_secs(1);

        assert_eq!(hear(&engine, "One.", short, 9), [1000, 1000, 1000]);
        assert!(!kept.has(key_of("One.")), "it was cut because somebody waited");
        assert_eq!(hear(&engine, "One.", Duration::MAX, 1), [2000]);
        assert!(!kept.has(key_of("One.")), "and nobody heard the end of it");
        assert_eq!(hear(&engine, "break", Duration::MAX, 9), [2000]);
        assert!(!kept.has(key_of("break")), "nor of this one");

        assert_eq!(hear(&engine, "One.", Duration::MAX, 9), [2000, 1000]);
        let whole = kept.get(key_of("One.")).expect("all of it was said");
        assert_eq!((whole.samples.len(), whole.words.len()), (3000, 3));
        assert_eq!(hear(&engine, "One.", short, 9), [3000], "now it is there at once");

        assert_eq!(hear(&engine, "Two.", ENOUGH, 9), [3000]);
        assert!(kept.has(key_of("Two.")), "there was time for all of it");
    }

    fn key_of(text: &str) -> Key {
        Key::new("fake", "a", Speed::NORMAL, text, "")
    }

    #[test]
    fn a_folder_that_cannot_be_written_to_does_not_keep_anybody_from_speaking() {
        let folder = Folder::new("unwritable");
        fs::create_dir_all(folder.0.parent().unwrap()).unwrap();
        // A file where the folder should be.
        fs::write(&folder.0, "x").unwrap();
        let engine = Keeping::new(Arc::new(Fake::default()), Arc::new(Kept::open(&folder.0, LARGE)));
        assert_eq!(engine.speak("One.", "a", Speed::NORMAL).unwrap(), utterance());
        fs::remove_file(&folder.0).unwrap();
    }
}
