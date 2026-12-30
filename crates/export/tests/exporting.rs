//! An export as the app makes one: the files that come out, what a program that is not ours
//! reads in them, and what is left when it is stopped, repeated or pointed at a wrong place.
#![cfg(feature = "lame")]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use readaloud_export::{
    Chapter, Document, Export, ExportError, Finished, Go, Progress, Reading, SAMPLE_RATE,
};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::{TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;

const RECORD: &str = ".read-aloud.json";
/// How many pieces the sound of a chapter comes in here, and how long each is.
const PIECES: usize = 4;
const PIECE: usize = 7000;

/// A folder of its own for one test, removed at its end. What is exported goes into `music`
/// inside it, so that a file beside that one is seen.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("readaloud-export-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("music")).unwrap();
        Self(folder)
    }

    fn music(&self) -> PathBuf {
        self.0.join("music")
    }

    /// Every file under the folder, by its path from there.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        fn walk(folder: &Path, root: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, found);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
                    found.insert(name, fs::read(&path).unwrap());
                }
            }
        }
        let mut found = BTreeMap::new();
        walk(&self.0, &self.0, &mut found);
        found
    }

    /// The names of all files but the records.
    fn names(&self) -> Vec<String> {
        self.files().into_keys().filter(|name| !name.ends_with(RECORD)).collect()
    }

    /// The names of what is in `music` itself.
    fn top(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.music())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn document(title: &str, chapters: &[Option<&str>]) -> Document {
    let chapter = |(number, title): (usize, &Option<&str>)| Chapter {
        title: title.map(str::to_string),
        text: format!("The text of number {number} in {title:?}."),
        manner: String::new(),
    };
    Document {
        title: title.to_string(),
        author: Some("Herman Melville".to_string()),
        chapters: chapters.iter().enumerate().map(chapter).collect(),
    }
}

fn book() -> Document {
    document("Moby-Dick", &[Some("Loomings"), Some("The Carpet-Bag"), None])
}

fn article() -> Document {
    document("On Whales", &[None])
}

fn reading(voice: &str, speed: &str) -> Reading {
    Reading { engine: "kokoro".to_string(), voice: voice.to_string(), speed: speed.to_string() }
}

fn heart() -> Reading {
    reading("af_heart", "1")
}

/// A tone, higher for every chapter, that swells and fades a few times in a second.
fn tone(chapter: usize, samples: usize) -> Vec<f32> {
    let tone = 220.0 * (chapter + 1) as f32;
    (0..samples)
        .map(|n| {
            let time = std::f32::consts::TAU * n as f32 / SAMPLE_RATE as f32;
            0.5 * (tone * time).sin() * (3.0 * time).sin()
        })
        .collect()
}

fn sound(chapter: usize) -> Vec<Result<Vec<f32>, Infallible>> {
    tone(chapter, PIECES * PIECE).chunks(PIECE).map(|piece| Ok(piece.to_vec())).collect()
}

fn go_on(_: Progress) -> Go {
    Go::On
}

fn export(document: &Document, reading: &Reading, folder: &Path) -> Result<Finished, ExportError> {
    Export::prepare(document, reading, folder)?.run(sound, &mut go_on)
}

/// Runs an export and stops it in the middle of a chapter.
fn stop_in(chapter: usize, document: &Document, reading: &Reading, folder: &Path) {
    let mut progress = |now: Progress| {
        if now.chapter == chapter && now.chapter_audio > Duration::from_millis(500) {
            Go::Stop
        } else {
            Go::On
        }
    };
    let stopped = Export::prepare(document, reading, folder).unwrap().run(sound, &mut progress);
    assert!(matches!(stopped, Err(ExportError::Stopped)), "{stopped:?}");
}

/// What another program finds in a file.
struct Heard {
    tags: BTreeMap<String, String>,
    sample_rate: u32,
    channels: usize,
    samples: Vec<f32>,
}

fn hear(path: &Path) -> Heard {
    let stream = MediaSourceStream::new(Box::new(fs::File::open(path).unwrap()), Default::default());
    let probe = symphonia::default::get_probe();
    let mut format = probe.probe(&Hint::new(), stream, Default::default(), Default::default()).unwrap();
    let mut tags = BTreeMap::new();
    if let Some(found) = format.metadata().skip_to_latest() {
        tags.extend(found.media.tags.iter().map(|tag| (tag.raw.key.clone(), tag.raw.value.to_string())));
    }
    let track = format.default_track(TrackType::Audio).unwrap();
    let parameters = track.codec_params.as_ref().unwrap().audio().unwrap().clone();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&parameters, &AudioDecoderOptions::default())
        .unwrap();
    let mut heard = Heard { tags, sample_rate: 0, channels: 0, samples: Vec::new() };
    while let Some(packet) = format.next_packet().unwrap() {
        let decoded = decoder.decode(&packet).unwrap();
        heard.sample_rate = decoded.spec().rate();
        heard.channels = decoded.num_planes();
        let mut piece: Vec<f32> = Vec::new();
        decoded.copy_to_vec_interleaved(&mut piece);
        heard.samples.extend(piece);
    }
    heard
}

/// How alike two sounds are: 1 for the same, 0 for nothing in common.
fn likeness(one: &[f32], other: &[f32]) -> f32 {
    let product = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    product(one, other) / (product(one, one) * product(other, other)).sqrt()
}

#[test]
fn a_document_of_one_chapter_becomes_one_file() {
    let scratch = Scratch::new("one");
    let finished = export(&article(), &heart(), &scratch.music()).unwrap();
    assert_eq!(scratch.names(), ["music/On Whales.mp3"]);
    assert_eq!(finished.path, scratch.music().join("On Whales.mp3"));
    assert_eq!((finished.written, finished.audio), (1, Duration::from_millis(1166)));
}

#[test]
fn a_document_of_several_chapters_becomes_a_folder_of_numbered_files() {
    let scratch = Scratch::new("several");
    let finished = export(&book(), &heart(), &scratch.music()).unwrap();
    let names = ["01 Loomings.mp3", "02 The Carpet-Bag.mp3", "03 Chapter 3.mp3"];
    assert_eq!(scratch.names(), names.map(|name| format!("music/Moby-Dick/{name}")));
    assert_eq!(finished.path, scratch.music().join("Moby-Dick"));
    assert_eq!((finished.written, finished.audio), (3, Duration::from_millis(3500)));
}

#[test]
fn whatever_the_titles_say_the_files_stay_in_their_folder() {
    let long = "never ending ".repeat(24);
    let titles = [
        "../../escaped",
        "..",
        "/etc/passwd",
        "C:\\Windows\\evil",
        "CON",
        "nul.txt",
        "",
        "   ",
        "???",
        "\u{202e}3pm.exe",
        "a\0b\nc",
        ".hidden",
        "Dots...",
        "👩‍🚀🚀 to the moon",
        "東京物語",
        &long,
    ];
    let scratch = Scratch::new("hostile");
    for (number, title) in titles.into_iter().enumerate() {
        let music = scratch.music().join(number.to_string());
        fs::create_dir(&music).unwrap();
        export(&document(title, &[Some(title)]), &heart(), &music).unwrap();
        export(&document(title, &[Some(title), None]), &heart(), &music).unwrap();
        let mine: Vec<String> = scratch
            .names()
            .into_iter()
            .filter(|name| name.starts_with(&format!("music/{number}/")))
            .collect();
        assert_eq!(mine.len(), 3, "{title:?}: {mine:?}");
        let deep = mine.iter().filter(|name| name.split('/').count() == 4).count();
        assert_eq!(deep, 2, "the chapters are in one folder more, for {title:?}: {mine:?}");
        for part in mine.iter().flat_map(|name| name.split('/')) {
            assert!(part.len() < 100 && !part.starts_with('.') && !part.ends_with([' ', '.']), "{part:?}");
            assert!(!part.contains(|letter: char| letter.is_control() || "<>:\"\\|?*".contains(letter)));
        }
    }
    assert_eq!(scratch.names().len(), titles.len() * 3, "and nothing is anywhere else");
}

#[test]
fn the_tags_say_what_it_is_and_which_part() {
    let scratch = Scratch::new("tags");
    let mut poems = document("Стихи & Co.", &[Some("AC/DC: Who?"), Some("L'été 🚀"), None]);
    export(&poems, &heart(), &scratch.music()).unwrap();
    let tags = |name: &str| hear(&scratch.music().join(name)).tags;
    let all = |title: &str, artist: &str, album: &str, track: &str| {
        [("TALB", album), ("TCON", "Audiobook"), ("TIT2", title), ("TPE1", artist), ("TRCK", track)]
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .into()
    };
    let expected: [(&str, BTreeMap<_, _>); 3] = [
        ("01 AC DC Who.mp3", all("AC/DC: Who?", "Herman Melville", "Стихи & Co.", "1/3")),
        ("02 L'été 🚀.mp3", all("L'été 🚀", "Herman Melville", "Стихи & Co.", "2/3")),
        ("03 Chapter 3.mp3", all("Chapter 3", "Herman Melville", "Стихи & Co.", "3/3")),
    ];
    for (name, expected) in expected {
        assert_eq!(tags(&format!("Стихи & Co/{name}")), expected);
    }

    // A file that stands alone has the document's title, whatever its one chapter is called.
    poems.chapters.truncate(1);
    poems.author = Some("  ".to_string());
    export(&poems, &heart(), &scratch.music()).unwrap();
    assert_eq!(tags("Стихи & Co.mp3"), all("Стихи & Co.", "Read Aloud", "Стихи & Co.", "1/1"));
    export(&document("", &[None]), &heart(), &scratch.music()).unwrap();
    assert_eq!(tags("Untitled.mp3"), all("Untitled", "Herman Melville", "Untitled", "1/1"));
}

#[test]
fn the_sound_comes_back_whole_and_alike() {
    let scratch = Scratch::new("sound");
    export(&book(), &heart(), &scratch.music()).unwrap();
    for (chapter, name) in ["01 Loomings", "02 The Carpet-Bag", "03 Chapter 3"].into_iter().enumerate() {
        let heard = hear(&scratch.music().join(format!("Moby-Dick/{name}.mp3")));
        assert_eq!((heard.sample_rate, heard.channels), (SAMPLE_RATE, 1));
        // The file says how much the encoder added at both ends, so this player leaves it out.
        assert_eq!(heard.samples.len(), PIECES * PIECE);
        let alike = likeness(&heard.samples, &tone(chapter, PIECES * PIECE));
        assert!(alike > 0.999, "chapter {chapter} is {alike} like what went in");
    }
}

#[test]
fn the_sound_follows_the_tag_at_96_kilobits_a_second() {
    let scratch = Scratch::new("rate");
    let ten_seconds = |_| [Ok::<_, Infallible>(tone(1, 10 * SAMPLE_RATE as usize))];
    let prepared = Export::prepare(&article(), &heart(), &scratch.music()).unwrap();
    let path = prepared.run(ten_seconds, &mut go_on).unwrap().path;
    let bytes = fs::read(path).unwrap();
    assert_eq!(bytes[..5], *b"ID3\x03\0", "version 2.3");
    let tag = 10 + bytes[6..10].iter().fold(0, |size, byte| size << 7 | usize::from(*byte));
    let frame = &bytes[tag..];
    assert_eq!(frame[..2], [0xff, 0xf3], "MPEG-2, layer 3");
    assert!(frame[..200].windows(4).any(|four| four == b"Info"), "a frame that says how long it is");
    let kilobits = frame.len() as f64 * 8.0 / 10.0 / 1000.0;
    assert!((95.5..98.0).contains(&kilobits), "{kilobits}");
}

#[test]
fn a_chapter_without_sound_and_samples_that_are_no_sound_do_no_harm() {
    let scratch = Scratch::new("odd-sound");
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -5.0, f32::MIN_POSITIVE];
    let speak = |chapter: usize| match chapter {
        0 => Vec::new(),
        1 => vec![Ok::<_, Infallible>(Vec::new())],
        _ => vec![Ok(odd.repeat(4000))],
    };
    let prepared = Export::prepare(&book(), &heart(), &scratch.music()).unwrap();
    assert_eq!(prepared.run(speak, &mut go_on).unwrap().written, 3);
    let folder = scratch.music().join("Moby-Dick");
    assert!(hear(&folder.join("01 Loomings.mp3")).samples.len() < 4000);
    let heard = hear(&folder.join("03 Chapter 3.mp3")).samples;
    assert_eq!(heard.len(), 24_000);
    assert!(heard.iter().all(|sample| sample.is_finite()));
}

#[test]
fn progress_counts_the_chapter_and_the_whole() {
    let scratch = Scratch::new("progress");
    let mut told = Vec::new();
    let mut progress = |now: Progress| {
        let (chapter, all) = (now.chapter_audio.as_millis(), now.audio.as_millis());
        told.push((now.chapter, now.chapters, chapter, all));
        Go::On
    };
    Export::prepare(&book(), &heart(), &scratch.music()).unwrap().run(sound, &mut progress).unwrap();
    assert_eq!(told.len(), 3 * (1 + PIECES));
    assert_eq!(told[..3], [(0, 3, 0, 0), (0, 3, 291, 291), (0, 3, 583, 583)]);
    assert_eq!(told[PIECES..PIECES + 3], [(0, 3, 1166, 1166), (1, 3, 0, 1166), (1, 3, 291, 1458)]);
    assert_eq!(told.last(), Some(&(2, 3, 1166, 3500)));
}

#[test]
fn a_stopped_export_leaves_whole_chapters_and_is_carried_on_after_them() {
    let scratch = Scratch::new("stop");
    stop_in(1, &book(), &heart(), &scratch.music());
    assert_eq!(scratch.names(), ["music/Moby-Dick/01 Loomings.mp3"]);
    let first = scratch.files();

    let prepared = Export::prepare(&book(), &heart(), &scratch.music()).unwrap();
    assert_eq!(prepared.chapters_there().collect::<Vec<_>>(), [true, false, false]);
    assert_eq!(prepared.outdated().len(), 0);
    let asked = RefCell::new(Vec::new());
    let mut begun = Vec::new();
    let speak = |chapter| {
        asked.borrow_mut().push(chapter);
        sound(chapter)
    };
    let mut progress = |now: Progress| {
        begun.push(now.audio);
        Go::On
    };
    let finished = prepared.run(speak, &mut progress).unwrap();
    assert_eq!(*asked.borrow(), [1, 2], "the first chapter is not asked for again");
    assert_eq!(begun[0], Duration::from_millis(1166), "and is counted as there");
    assert_eq!((finished.written, finished.audio), (2, Duration::from_millis(3500)));
    let after = scratch.files();
    assert_eq!(after.len(), 4);
    let loomings = "music/Moby-Dick/01 Loomings.mp3";
    assert_eq!(after[loomings], first[loomings], "nor touched");

    assert_eq!(export(&book(), &heart(), &scratch.music()).unwrap().written, 0, "and then all is there");
}

#[test]
fn an_export_that_is_stopped_before_a_chapter_is_whole_leaves_nothing() {
    let scratch = Scratch::new("stop-early");
    stop_in(0, &book(), &heart(), &scratch.music());
    stop_in(0, &article(), &heart(), &scratch.music());
    assert_eq!(scratch.top(), Vec::<String>::new());
}

#[test]
fn an_export_that_was_cut_off_is_carried_on() {
    let scratch = Scratch::new("cut-off");
    stop_in(1, &book(), &heart(), &scratch.music());
    // As the computer leaves it when the power goes: in the second chapter of the book, and in
    // the first of another.
    let folder = scratch.music().join("Moby-Dick");
    fs::write(folder.join("02 The Carpet-Bag.mp3.unfinished"), [0x55; 5000]).unwrap();
    assert_eq!(export(&book(), &heart(), &scratch.music()).unwrap().written, 2);
    assert_eq!(scratch.names().len(), 3);

    fs::remove_file(folder.join("01 Loomings.mp3")).unwrap();
    fs::remove_file(folder.join("02 The Carpet-Bag.mp3")).unwrap();
    fs::rename(folder.join("03 Chapter 3.mp3"), folder.join("01 Loomings.mp3.unfinished")).unwrap();
    assert_eq!(export(&book(), &heart(), &scratch.music()).unwrap().written, 3);
    assert_eq!(scratch.names().len(), 3);
}

#[test]
fn another_voice_or_speed_is_noticed_and_never_mixed_with_the_old_one() {
    for (number, other) in [reading("bf_emma", "1"), reading("af_heart", "1.5")].into_iter().enumerate() {
        let scratch = Scratch::new(&format!("voice-{number}"));
        export(&book(), &heart(), &scratch.music()).unwrap();
        let old = scratch.files();

        let prepared = Export::prepare(&book(), &other, &scratch.music()).unwrap();
        assert!(prepared.chapters_there().all(|there| !there));
        assert_eq!(prepared.outdated().collect::<Vec<_>>(), [&heart(); 3]);
        let quieter = |chapter| {
            [Ok::<_, Infallible>(tone(chapter, 20_000).iter().map(|sample| sample / 2.0).collect())]
        };
        let mut progress = |now: Progress| {
            let files = scratch.files();
            let old_ones = old.iter().filter(|(name, bytes)| files.get(*name) == Some(*bytes)).count();
            let expected = if now.chapter == 0 { old.len() } else { 0 };
            assert_eq!(old_ones, expected, "in chapter {}", now.chapter);
            Go::On
        };
        assert_eq!(prepared.run(quieter, &mut progress).unwrap().written, 3);
        assert_eq!(scratch.names().len(), 3);
        assert_eq!(export(&book(), &other, &scratch.music()).unwrap().written, 0);
    }
}

#[test]
fn the_old_voice_stays_when_nothing_comes_of_the_new_one() {
    let scratch = Scratch::new("voice-kept");
    export(&book(), &heart(), &scratch.music()).unwrap();
    let old = scratch.files();
    stop_in(0, &book(), &reading("bf_emma", "1"), &scratch.music());
    assert_eq!(scratch.files(), old);
}

#[test]
fn only_the_chapters_whose_text_changed_are_made_again() {
    let scratch = Scratch::new("text");
    export(&book(), &heart(), &scratch.music()).unwrap();
    let mut changed = book();
    changed.chapters[1].text.push_str(" With one more sentence.");
    let prepared = Export::prepare(&changed, &heart(), &scratch.music()).unwrap();
    assert_eq!(prepared.chapters_there().collect::<Vec<_>>(), [true, false, true]);
    assert_eq!(prepared.outdated().len(), 1);
    assert_eq!(prepared.run(sound, &mut go_on).unwrap().written, 1);

    // One chapter fewer: what is left over goes too.
    changed.chapters.pop();
    let finished = export(&changed, &heart(), &scratch.music()).unwrap();
    assert_eq!((finished.written, finished.audio), (0, Duration::from_millis(2333)));
    let left = ["01 Loomings.mp3", "02 The Carpet-Bag.mp3"].map(|name| format!("music/Moby-Dick/{name}"));
    assert_eq!(scratch.names(), left);
}

#[test]
fn only_the_chapters_in_which_a_word_is_said_otherwise_are_made_again_and_each_stays_until_then() {
    let scratch = Scratch::new("manner");
    export(&book(), &heart(), &scratch.music()).unwrap();
    let old = scratch.files();
    let mut changed = book();
    for chapter in [0, 2] {
        changed.chapters[chapter].manner = "Queequeg\tKWEE-kweg\n".to_string();
    }
    let prepared = Export::prepare(&changed, &heart(), &scratch.music()).unwrap();
    assert_eq!(prepared.chapters_there().collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(prepared.outdated().collect::<Vec<_>>(), [&heart(); 2]);
    let quieter =
        |chapter| [Ok::<_, Infallible>(tone(chapter, 20_000).iter().map(|sample| sample / 2.0).collect())];
    let mut progress = |now: Progress| {
        // Nobody has a book with holes in it meanwhile: it is all in one voice.
        assert_eq!(scratch.names().iter().filter(|name| name.ends_with(".mp3")).count(), 3);
        let files = scratch.files();
        let last = "music/Moby-Dick/03 Chapter 3.mp3";
        assert_eq!(files[last], old[last], "in chapter {}", now.chapter);
        Go::On
    };
    assert_eq!(prepared.run(quieter, &mut progress).unwrap().written, 2);
    assert_eq!(scratch.names().len(), 3);

    let prepared = Export::prepare(&changed, &heart(), &scratch.music()).unwrap();
    assert!(prepared.chapters_there().all(|there| there));
    assert_eq!(prepared.outdated().len(), 0);
    // What is noted beside the files is a fingerprint: they are taken along to other devices.
    let record = String::from_utf8(scratch.files()["music/Moby-Dick/.read-aloud.json"].clone()).unwrap();
    assert!(record.contains("manner") && !record.contains("Queequeg"), "{record}");

    // And back again.
    assert_eq!(Export::prepare(&book(), &heart(), &scratch.music()).unwrap().outdated().len(), 2);
}

#[test]
fn a_record_from_before_there_were_manners_still_counts() {
    let scratch = Scratch::new("no-manner");
    export(&book(), &heart(), &scratch.music()).unwrap();
    let record = String::from_utf8(scratch.files()["music/Moby-Dick/.read-aloud.json"].clone()).unwrap();
    assert!(!record.contains("manner"), "where there is none, none is written: {record}");
    assert_eq!(export(&book(), &heart(), &scratch.music()).unwrap().written, 0);
}

#[test]
fn single_files_in_one_folder_know_nothing_of_each_other() {
    let scratch = Scratch::new("singles");
    let other = document("On Ships", &[None]);
    export(&article(), &heart(), &scratch.music()).unwrap();
    export(&other, &heart(), &scratch.music()).unwrap();
    let before = scratch.files();
    assert_eq!(export(&article(), &heart(), &scratch.music()).unwrap().written, 0);
    assert_eq!(export(&article(), &reading("bf_emma", "1"), &scratch.music()).unwrap().written, 1);
    assert_eq!(export(&other, &heart(), &scratch.music()).unwrap().written, 0, "it is still known");
    assert_eq!(scratch.files()["music/On Ships.mp3"], before["music/On Ships.mp3"]);
}

#[test]
fn what_is_not_from_this_export_is_not_touched() {
    let refused = |document: &Document, folder: &Path, expected: &Path| match Export::prepare(
        document,
        &heart(),
        folder,
    ) {
        Err(ExportError::NameTaken { path }) => assert_eq!(path, expected),
        other => panic!("expected NameTaken, got {other:?}"),
    };
    let scratch = Scratch::new("taken");
    let music = scratch.music();
    let (file, folder) = (music.join("On Whales.mp3"), music.join("Moby-Dick"));

    fs::write(&file, "a song of that name").unwrap();
    refused(&article(), &music, &file);
    fs::write(&folder, "a file where the folder would be").unwrap();
    refused(&book(), &music, &folder);
    fs::remove_file(&folder).unwrap();
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("01 Loomings.mp3"), "somebody else's reading").unwrap();
    refused(&book(), &music, &folder);
    assert_eq!(scratch.names().len(), 2);
    assert_eq!(fs::read(&file).unwrap(), b"a song of that name");
    assert_eq!(fs::read(folder.join("01 Loomings.mp3")).unwrap(), b"somebody else's reading");

    // An empty folder is as good as none.
    fs::remove_file(folder.join("01 Loomings.mp3")).unwrap();
    export(&book(), &heart(), &music).unwrap();
    // One of its files is put in the place of a chapter by hand.
    fs::rename(folder.join("01 Loomings.mp3"), folder.join("04 The Counterpane.mp3")).unwrap();
    let mut longer = book();
    let (title, text) = (Some("The Counterpane".to_string()), "More.".to_string());
    longer.chapters.push(Chapter { title, text, manner: String::new() });
    refused(&longer, &music, &folder.join("04 The Counterpane.mp3"));
}

#[test]
fn another_document_of_the_same_title_does_not_replace_this_one() {
    let scratch = Scratch::new("same-title");
    export(&book(), &heart(), &scratch.music()).unwrap();
    export(&article(), &heart(), &scratch.music()).unwrap();
    let before = scratch.files();
    for mut other in [book(), article()] {
        other.chapters.iter_mut().for_each(|chapter| chapter.text.insert_str(0, "Something else. "));
        let refused = Export::prepare(&other, &heart(), &scratch.music());
        assert!(matches!(refused, Err(ExportError::NameTaken { .. })), "{refused:?}");
    }
    assert_eq!(scratch.files(), before);
}

#[test]
fn a_name_that_was_taken_in_the_meantime_is_not_written_over() {
    let scratch = Scratch::new("meantime");
    let file = scratch.music().join("On Whales.mp3");
    let mut progress = |_: Progress| {
        fs::write(&file, "it was not there before").unwrap();
        Go::On
    };
    let prepared = Export::prepare(&article(), &heart(), &scratch.music()).unwrap();
    let refused = prepared.run(sound, &mut progress);
    assert!(matches!(refused, Err(ExportError::NameTaken { .. })), "{refused:?}");
    assert_eq!(scratch.top(), ["On Whales.mp3"]);
    assert_eq!(fs::read(&file).unwrap(), b"it was not there before");
}

#[test]
fn a_record_that_is_damaged_or_was_made_to_do_harm_does_none() {
    let scratch = Scratch::new("record");
    let folder = scratch.music().join("Moby-Dick");
    fs::write(scratch.0.join("precious.mp3"), "not to be deleted").unwrap();
    export(&book(), &heart(), &scratch.music()).unwrap();
    let record = fs::read_to_string(folder.join(RECORD)).unwrap();

    let reaching_out = record.replace("02 The Carpet-Bag.mp3", "../../precious.mp3");
    assert_ne!(reaching_out, record);
    fs::write(folder.join(RECORD), reaching_out).unwrap();
    fs::remove_file(folder.join("02 The Carpet-Bag.mp3")).unwrap();
    export(&book(), &reading("bf_emma", "1"), &scratch.music()).unwrap();
    assert!(scratch.names().contains(&"precious.mp3".to_string()));

    for damaged in ["", "{", "[]", &record.replace("\"version\": 1", "\"version\": 2")] {
        fs::write(folder.join(RECORD), damaged).unwrap();
        let refused = Export::prepare(&book(), &heart(), &scratch.music());
        assert!(matches!(refused, Err(ExportError::NameTaken { .. })), "{refused:?}");
    }
    assert_eq!(scratch.names().len(), 4);
}

#[test]
fn a_place_that_cannot_be_written_to_is_named_in_the_error() {
    let scratch = Scratch::new("nowhere");
    let (missing, file) = (scratch.0.join("unplugged"), scratch.0.join("a file"));
    fs::write(&file, "").unwrap();
    for place in [&missing, &file] {
        match export(&book(), &heart(), place) {
            Err(ExportError::CannotWrite { path, .. }) => assert_eq!(path, *place),
            other => panic!("expected CannotWrite, got {other:?}"),
        }
    }
    assert!(!missing.exists(), "a disk that is not plugged in is not made up");
}

#[test]
fn an_error_of_the_voice_ends_the_export_and_is_passed_on() {
    let scratch = Scratch::new("speech");
    let speak = |chapter: usize| {
        let mut pieces: Vec<Result<Vec<f32>, String>> = vec![Ok(tone(chapter, PIECE))];
        pieces.extend((chapter == 1).then(|| Err("the voice is gone".to_string())));
        pieces
    };
    let failed = Export::prepare(&book(), &heart(), &scratch.music()).unwrap().run(speak, &mut go_on);
    match failed {
        Err(ExportError::Speech(error)) => assert_eq!(error.to_string(), "the voice is gone"),
        other => panic!("expected Speech, got {other:?}"),
    }
    assert_eq!(scratch.names(), ["music/Moby-Dick/01 Loomings.mp3"]);
}

#[test]
fn a_document_without_chapters_is_refused() {
    let scratch = Scratch::new("empty");
    let refused = Export::prepare(&document("Nothing", &[]), &heart(), &scratch.music());
    assert!(matches!(refused, Err(ExportError::NoChapters)));
}
