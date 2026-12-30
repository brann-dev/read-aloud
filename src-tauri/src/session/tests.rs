use super::*;
use crate::contract::{EntryState, Progress, Spoken};
use crate::testing::{self, Folder, Stage, stage, stage_without_voices};
use readaloud_core::loudness::{loudness, peak};
use readaloud_core::speech::LOUDEST;
use readaloud_core::wav::Sound;
use readaloud_library::{Failure, FailureKind, Origin};

const TEXT: &str = "The Notebook\n\nOne. Two. Three.";

fn add_book(stage: &Stage, title: &str, chapters: &[&str]) -> DocumentId {
    let arrival = Arrival { title: title.to_string(), kind: Kind::Epub, source: None, origin: None };
    let contents = Contents { chapters: testing::chapters(chapters), ..Contents::default() };
    stage.session.shelf.change(|library| library.add(&arrival, &contents)).unwrap().id
}

fn progress(stage: &Stage, id: DocumentId) -> Progress {
    let library = stage.session.library().unwrap();
    let entry = library.entries.into_iter().find(|entry| entry.id == id).expect("it is in the list");
    let EntryState::Ready { progress, .. } = entry.state else { panic!("it is ready") };
    progress
}

fn chapter_of(stage: &Stage, id: DocumentId) -> Option<usize> {
    match progress(stage, id) {
        Progress::Started { chapter, .. } => Some(chapter),
        _ => None,
    }
}

const fn place(chapter: usize, sentence: usize) -> Place {
    Place { chapter, sentence }
}

#[test]
fn an_added_text_is_called_by_its_first_line_or_by_the_title_it_is_given() {
    let folder = Folder::new("titles");
    let stage = stage(&folder);
    assert_eq!(stage.session.add_text(TEXT.to_string(), None).unwrap().title, "The Notebook");
    assert_eq!(stage.session.add_text(TEXT.to_string(), Some("  Mine ")).unwrap().title, "Mine");
    assert_eq!(stage.session.add_text(TEXT.to_string(), Some(" ")).unwrap().title, "The Notebook");
    let library = stage.session.library().unwrap();
    assert_eq!(library.entries.len(), 3);
    assert!(library.entries.iter().all(|entry| entry.kind == "pasted"));
    assert_eq!((library.last_opened, library.problem), (None, None));
}

#[test]
fn a_text_without_words_is_not_added() {
    let folder = Folder::new("no-words");
    let stage = stage(&folder);
    for text in ["", " \n\n ", "?! \u{2026}"] {
        let refused = stage.session.add_text(text.to_string(), None).unwrap_err();
        assert_eq!(refused.kind, ProblemKind::NoWords);
    }
    assert!(stage.session.library().unwrap().entries.is_empty());
}

#[test]
fn the_story_takes_two_to_three_minutes_and_has_a_title() {
    let folder = Folder::new("story");
    let stage = stage(&folder);
    let entry = stage.session.add_story().unwrap();
    assert_eq!(entry.title, STORY.lines().next().unwrap());
    let EntryState::Ready { estimated_ms, .. } = entry.state else { panic!("it is ready") };
    assert!((120_000..=180_000).contains(&estimated_ms), "{estimated_ms} ms");
    let document = stage.session.open(entry.id).unwrap();
    assert_eq!((document.headings, document.sentences[0].paragraph), (vec![0], 0), "its title is one");
    assert_eq!(document.sentences[0].text, entry.title);
}

#[test]
fn the_place_is_there_when_the_app_is_opened_again() {
    let folder = Folder::new("place");
    let id = {
        let stage = stage(&folder);
        let id = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
        assert_eq!(progress(&stage, id), Progress::NotStarted);
        stage.session.open(id).unwrap();
        stage.session.play(None);
        stage.until_playing(0, 0);
        stage.end_sentence(2);
        stage.until_playing(0, 1);
        stage.wait("the place to be kept", |stage| chapter_of(stage, id).is_some());
        stage.end_sentence(3);
        stage.until_playing(0, 2);
        stage.session.pause();
        stage.until("the pause", |event| matches!(event, Event::Playback(Playback::Paused(_))));
        id
    };

    let stage = stage(&folder);
    assert_eq!(stage.session.reading(), None, "nothing is opened by itself");
    assert_eq!(stage.session.library().unwrap().last_opened, Some(id));
    let Progress::Started { left_ms, chapter: 0, chapters: 1 } = progress(&stage, id) else {
        panic!("{:?}", progress(&stage, id))
    };
    assert_eq!(left_ms, u64::from(testing::chapters(&["Two. Three."])[0].estimated_ms));

    let document = stage.session.open(id).unwrap();
    assert_eq!((document.title.as_str(), document.sentence), ("The Notebook", 2));
    assert_eq!(document.sentences[2].text, "Two.");
    assert_eq!(stage.session.playback(), Playback::Idle(place(0, 2)));
    stage.session.play(None);
    stage.until_playing(0, 2);
}

#[test]
fn a_document_from_an_older_version_gets_the_guesses_of_this_one_when_it_is_opened() {
    let folder = Folder::new("older");
    let stage = stage(&folder);
    let id = add_book(&stage, "Book", &["One. Two.", "Three."]);
    let length = |stage: &Stage| match &stage.session.library().unwrap().entries[0].state {
        EntryState::Ready { estimated_ms, .. } => *estimated_ms,
        other => panic!("{other:?}"),
    };
    let now = length(&stage);
    // As if the silences had been others when it was read in.
    stage.session.shelf.change(|library| library.note_lengths(id, &[400, 300])).unwrap();
    assert_eq!(length(&stage), 700);
    let document = stage.session.open(id).unwrap();
    assert_eq!(length(&stage), now);
    let shown: u32 = document.chapters.iter().map(|chapter| chapter.estimated_ms).sum();
    assert_eq!(u64::from(shown), now, "the player and the list say the same");
    // And when it is opened on a phone.
    stage.session.shelf.change(|library| library.note_lengths(id, &[400, 300])).unwrap();
    stage.session.open_elsewhere(id).unwrap();
    assert_eq!(length(&stage), now);
}

#[test]
fn a_sentence_that_was_asked_for_and_not_heard_yet_is_the_place_when_the_app_closes() {
    let folder = Folder::new("close");
    let stage = stage(&folder);
    let id = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.engine.think(true);
    stage.session.play(Some(place(0, 3)));
    stage.until("it to get ready", |event| *event == Event::Playback(Playback::Preparing(place(0, 3))));
    assert_eq!(progress(&stage, id), Progress::NotStarted, "nothing has been heard");
    stage.session.close();
    assert_eq!(stage.session.view(id, None).unwrap().sentence, 3);
    stage.engine.think(false);
}

#[test]
fn reading_carries_on_into_the_next_chapter_and_the_window_is_told() {
    let folder = Folder::new("chapters");
    let stage = stage(&folder);
    // The chapter in the middle is only a picture.
    let id = add_book(&stage, "Book", &["One. Two.", "", "Three."]);
    let document = stage.session.open(id).unwrap();
    assert_eq!((document.chapters.len(), document.chapter, document.sentences.len()), (3, 0, 2));
    stage.session.play(None);
    stage.until_playing(0, 0);
    stage.end_sentence(2);
    stage.until_playing(0, 1);
    stage.end_sentence(3);

    let seen = stage.until_playing(2, 0);
    let told =
        seen.iter().position(|event| matches!(event, Event::Reading(Some(Reading { chapter: 2, .. }))));
    assert_eq!(
        told,
        seen.len().checked_sub(2),
        "the chapter comes first, then what is heard of it: {seen:?}"
    );
    assert_eq!(stage.session.reading().map(|reading| reading.chapter), Some(2));
    stage.wait("the place to be kept", |stage| chapter_of(stage, id) == Some(2));

    stage.forward(60_000);
    stage.until("the end", |event| *event == Event::Playback(Playback::Finished));
    stage.wait("the end to be kept", |stage| progress(stage, id) == Progress::Finished);
    assert_eq!(stage.session.open(id).unwrap().chapter, 0, "it starts again from the beginning");
}

#[test]
fn it_plays_from_a_sentence_of_any_chapter_and_from_none_that_is_not_there() {
    let folder = Folder::new("jump");
    let stage = stage(&folder);
    let id = add_book(&stage, "Book", &["One. Two.", "Three. Four."]);
    stage.session.open(id).unwrap();
    stage.session.play(Some(place(0, 2)));
    stage.session.play(Some(place(5, 0)));
    stage.session.play(Some(place(1, 1)));
    let seen = stage.until_playing(1, 1);
    let started = |event: &&Event| matches!(event, Event::Playback(Playback::Preparing(_)));
    assert_eq!(seen.iter().filter(started).count(), 1, "{seen:?}");
}

#[test]
fn looking_at_another_document_changes_nothing_for_the_one_that_is_read() {
    let folder = Folder::new("view");
    let stage = stage(&folder);
    let first = add_book(&stage, "First", &["One. Two.", "Three. Four."]);
    let second = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    stage.session.open(first).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);

    let other = stage.session.view(second, None).unwrap();
    assert_eq!((other.id, other.chapter, other.sentence, other.sentences.len()), (second, 0, 0, 4));
    let chapter = stage.session.view(first, Some(1)).unwrap();
    assert_eq!((chapter.chapter, chapter.sentence, chapter.sentences.len()), (1, 0, 2));
    assert!(stage.session.view(first, Some(2)).is_err());

    let reading = Reading { id: first, title: "First".to_string(), chapter: 0 };
    assert_eq!(stage.session.reading(), Some(reading));
    assert!(matches!(stage.session.playback(), Playback::Playing(_)));
    assert_eq!(stage.session.library().unwrap().last_opened, Some(first), "looking is not opening");
}

#[test]
fn opening_another_document_stops_the_first_and_keeps_its_place() {
    let folder = Folder::new("another");
    let stage = stage(&folder);
    let first = add_book(&stage, "First", &["One. Two."]);
    let second = add_book(&stage, "Second", &["Three. Four."]);
    stage.session.open(first).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    stage.end_sentence(2);
    stage.until_playing(0, 1);
    stage.session.open(second).unwrap();

    let seen =
        stage.until("the other to be there", |event| *event == Event::Playback(Playback::Idle(place(0, 0))));
    let reading = Reading { id: second, title: "Second".to_string(), chapter: 0 };
    assert_eq!(seen[seen.len() - 2], Event::Reading(Some(reading)));
    assert_eq!(stage.session.view(first, None).unwrap().sentence, 1);
    assert_eq!(progress(&stage, second), Progress::NotStarted);
    let entries = stage.session.library().unwrap().entries;
    assert_eq!(entries.iter().map(|entry| entry.id).collect::<Vec<_>>(), [second, first]);
}

#[test]
fn removing_the_document_that_is_read_stops_it() {
    let folder = Folder::new("remove");
    let stage = stage(&folder);
    let id = add_book(&stage, "Book", &["One. Two. Three."]);
    let other = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    // The speakers are given two at a time: no third is on its way when it is removed.
    stage.wait("the sentence after it", |stage| stage.given() == 2);

    stage.session.remove(other).unwrap();
    assert!(matches!(stage.session.playback(), Playback::Playing(_)), "another one is not its business");
    stage.session.remove(id).unwrap();
    assert_eq!(stage.session.reading(), None);
    assert_eq!(stage.session.playback(), Playback::Idle(place(0, 0)));
    stage.until("the window to be told", |event| *event == Event::Reading(None));
    assert!(stage.session.library().unwrap().entries.is_empty());

    // Nothing is left to play, and nothing that is left wants to be kept.
    stage.session.play(None);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stage.given(), 2);
    assert_eq!(stage.session.library().unwrap().problem, None);
    assert!(stage.session.open(id).is_err());
}

#[test]
fn a_new_name_is_told_to_the_list_and_to_the_one_who_reads() {
    let folder = Folder::new("rename");
    let stage = stage(&folder);
    let id = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.session.rename(id, "  Another name ").unwrap();
    stage.session.rename(id, "   ").unwrap();
    assert_eq!(stage.session.reading().unwrap().title, "Another name");
    assert_eq!(stage.session.library().unwrap().entries[0].title, "Another name");
    stage.until(
        "the list",
        |event| matches!(event, Event::Library(library) if library.entries[0].title == "Another name"),
    );
}

#[test]
fn what_is_not_read_in_cannot_be_opened_and_stays_in_the_list() {
    let folder = Folder::new("unready");
    let stage = stage(&folder);
    let arrival = Arrival {
        title: "report.pdf".to_string(),
        kind: Kind::Pdf,
        source: None,
        origin: Some(Origin { address: "/somewhere/report.pdf".to_string(), device: Device::Computer }),
    };
    let id = stage.session.shelf.change(|library| library.add_reading(&arrival)).unwrap().id;
    assert!(stage.session.open(id).is_err());
    assert!(stage.session.view(id, None).is_err());

    let failure = Failure { kind: FailureKind::PicturesOnly, detail: "12 pages".to_string() };
    stage.session.shelf.change(|library| library.fail(id, &failure)).unwrap();
    assert!(stage.session.open(id).is_err());
    assert_eq!(stage.session.reading(), None);
    let state = stage.session.library().unwrap().entries.remove(0).state;
    let problem = Problem { kind: ProblemKind::PicturesOnly, detail: "12 pages".to_string() };
    assert_eq!(state, EntryState::Failed { problem });
}

#[test]
fn a_library_that_cannot_be_used_is_said_and_texts_can_still_be_heard() {
    let folder = Folder::new("newer");
    {
        stage(&folder).session.add_text(TEXT.to_string(), None).unwrap();
    }
    // The version is a number at a fixed place in the file's first page.
    let mut bytes = std::fs::read(folder.library()).unwrap();
    bytes[60..64].copy_from_slice(&900_u32.to_be_bytes());
    std::fs::write(folder.library(), &bytes).unwrap();

    let stage = stage(&folder);
    let library = stage.session.library().unwrap();
    assert!(library.entries.is_empty());
    assert_eq!(library.problem.map(|problem| problem.kind), Some(ProblemKind::LibraryNewer));
    let id = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    assert!(std::fs::read(folder.library()).unwrap() == bytes, "the file is left as it is");
}

#[test]
fn a_damaged_library_is_said_once_with_where_it_went() {
    let folder = Folder::new("damaged");
    std::fs::write(folder.library(), "no database, only words ".repeat(100)).unwrap();
    let problem = stage(&folder).session.library().unwrap().problem.expect("it is said");
    assert_eq!(problem.kind, ProblemKind::LibraryDamaged);
    assert!(problem.detail.contains("library-damaged-1.sqlite"), "{}", problem.detail);
    assert_eq!(stage(&folder).session.library().unwrap().problem, None);
}

#[test]
fn a_text_can_be_opened_before_the_voices_are_there() {
    let folder = Folder::new("no-voices");
    let stage = stage_without_voices(&folder);
    let id = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    assert_eq!(stage.session.open(id).unwrap().sentences.len(), 4);
    stage.session.play(None);
    stage.until("the failure", |event| matches!(event, Event::Playback(Playback::Failed { .. })));
    assert_eq!(progress(&stage, id), Progress::NotStarted);
}

#[test]
fn a_new_speed_is_heard_from_this_sentence_on_and_kept_for_the_next_start() {
    let folder = Folder::new("speed");
    {
        let stage = stage(&folder);
        assert_eq!(stage.session.speed(), Speed::NORMAL);
        let id = add_book(&stage, "Book", &["Abcd. Efgh."]);
        stage.session.open(id).unwrap();
        stage.session.play(None);
        stage.until_playing(0, 0);
        stage.session.set_speed(2.0).unwrap();
        stage.until_playing(0, 0);
        let Playback::Playing(spoken) = stage.session.playback() else { panic!("it plays") };
        // The word, and half of the silence before the next sentence.
        assert_eq!((spoken.position_ms, spoken.duration_ms, spoken.words[0].end_ms), (0, 2525, 2500));

        assert!(stage.session.set_speed(2.5).is_err());
        assert_eq!(stage.session.speed().factor(), 2.0);
        // What is said about lengths stays at normal speed.
        let document = stage.session.view(id, None).unwrap();
        assert_eq!(document.sentences[1].estimated_ms, 5 * 57);
    }
    let stage = stage(&folder);
    assert_eq!(stage.session.speed().factor(), 2.0);
    let id = stage.session.library().unwrap().entries[0].id;
    stage.session.open(id).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    let Playback::Playing(spoken) = stage.session.playback() else { panic!("it plays") };
    assert_eq!(spoken.duration_ms, 2525);
}

/// The samples of every voice in every set, by the names of their files, from the sources.
fn shipped() -> Vec<(String, Sound)> {
    let samples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join("samples");
    let name = |level: &str, voice: &str| {
        if level == STANDARD { voice.to_string() } else { format!("{level}-{voice}") }
    };
    let levels = crate::testing::all_levels();
    let names = levels.iter().flat_map(|level| level.voices.iter().map(|voice| name(level.id, &voice.id)));
    names
        .map(|name| {
            let sound = wav::read(&samples.join(format!("{name}.wav")));
            let sound = sound.unwrap_or_else(|error| panic!("{name}: {error}"));
            (name, sound)
        })
        .collect()
}

#[test]
fn every_voice_has_a_sample_of_about_four_seconds() {
    for (name, sound) in shipped() {
        let seconds = sound.samples.len() as f64 / f64::from(sound.sample_rate);
        assert!((3.0..=6.0).contains(&seconds), "{name}: {seconds} s");
    }
}

#[test]
fn the_samples_are_equally_loud_and_none_is_cut_off_at_full_scale() {
    for (name, sound) in shipped() {
        assert!(peak(&sound.samples) <= LOUDEST + 0.0001, "{name}");
        let loudness = loudness(&sound.samples, sound.sample_rate).expect("it speaks");
        // As loud as a page that is read (docs/results/speech-engines.md).
        assert!((loudness + 21.0).abs() < 0.1, "{name} is at {loudness:.2}");
    }
}

#[test]
fn the_samples_are_in_the_installers_of_all_three_systems() {
    // The Windows file's list takes the place of the other one: it must have them too.
    // And so must that of an installer with the voices for a graphics card.
    let files = [
        include_str!("../../tauri.conf.json"),
        include_str!("../../tauri.windows.conf.json"),
        include_str!("../../tauri.voices.conf.json"),
    ];
    for file in files {
        let resources =
            serde_json::from_str::<serde_json::Value>(file).unwrap()["bundle"]["resources"].clone();
        assert!(resources.to_string().contains(r#""resources/samples/*""#), "{resources}");
    }
}

#[test]
fn files_that_are_dropped_on_the_window_reach_the_page() {
    // With this on, Tauri takes them for itself and the page is given no files.
    let conf = |file| serde_json::from_str::<serde_json::Value>(file).unwrap();
    let windows = &conf(include_str!("../../tauri.conf.json"))["app"]["windows"];
    assert_eq!(windows[0]["dragDropEnabled"], false);
    // The Windows file changes only what it names, and a list of windows it had would replace this.
    assert!(conf(include_str!("../../tauri.windows.conf.json")).get("app").is_none());
}

#[test]
fn voices_can_be_chosen_and_their_samples_heard_before_they_are_downloaded() {
    let folder = Folder::new("sample");
    let stage = stage_without_voices(&folder);
    assert!(matches!(stage.session.setup(), Setup::Needed { .. }));
    let voices = stage.session.voices();
    assert_eq!(voices.len(), 12);
    stage.session.set_voice(&voices[1].id).unwrap();
    assert_eq!(stage.session.voice(), voices[1].id);

    let sample = |voice: &str| Event::Sample(Some(voice.to_string()));
    stage.session.sample("bm_george").unwrap();
    stage.until("George", |event| *event == sample("bm_george"));
    stage.session.sample("af_nicole").unwrap();
    let seen = stage.until("Nicole", |event| *event == sample("af_nicole"));
    assert!(seen.contains(&Event::Sample(None)), "{seen:?}");
    stage.forward(10_000);
    stage.until("the end of it", |event| *event == Event::Sample(None));
}

#[test]
fn a_sample_pauses_the_reading_and_play_stops_the_sample() {
    let folder = Folder::new("sample-reading");
    let stage = stage(&folder);
    let id = stage.session.add_text(TEXT.to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    stage.session.sample("af_heart").unwrap();
    let seen = stage.until("the sample", |event| *event == Event::Sample(Some("af_heart".to_string())));
    assert!(seen.iter().any(|event| matches!(event, Event::Playback(Playback::Paused(_)))), "{seen:?}");
    stage.session.play(None);
    let seen = stage.until_playing(0, 0);
    assert!(seen.contains(&Event::Sample(None)), "{seen:?}");
    stage.session.sample("af_heart").unwrap();
    stage.session.stop_sample();
    stage.until("it to stop", |event| *event == Event::Sample(None));
    assert!(matches!(stage.session.playback(), Playback::Paused(_)));
}

#[test]
fn a_voice_that_there_is_not_has_no_sample_and_cannot_be_chosen() {
    let folder = Folder::new("sample-unknown");
    let stage = stage(&folder);
    for voice in ["", "zz_nobody", "../samples/af_heart"] {
        assert!(stage.session.sample(voice).is_err(), "{voice}");
        assert!(stage.session.set_voice(voice).is_err(), "{voice}");
    }
    assert_eq!(stage.session.voice(), "af_heart");
}

/// Waits until the window is told how the sleep timer stands, and says what came before.
fn until_timer(stage: &Stage, choice: SleepChoice, minutes_left: Option<u32>) -> Vec<Event> {
    let timer = SleepTimer { choice, minutes_left };
    let seen = stage.until(&format!("{timer:?}"), |event| *event == Event::SleepTimer(timer));
    assert_eq!(stage.session.sleep_timer(), timer);
    seen
}

#[test]
fn the_reading_pauses_when_the_time_is_over_and_the_place_is_the_next_sentence() {
    let folder = Folder::new("sleep-minutes");
    let id = {
        let stage = stage(&folder);
        // A letter takes a second: 13 minutes 20, and then sentences of five seconds.
        let long = format!("{}. Abcd. Efgh. Ijkl.", "a".repeat(799));
        let id = add_book(&stage, "Book", &[&long]);
        stage.session.open(id).unwrap();
        assert_eq!(stage.session.sleep_timer(), SleepTimer { choice: SleepChoice::Off, minutes_left: None });
        stage.session.set_sleep_timer(SleepChoice::Minutes(15)).unwrap();
        until_timer(&stage, SleepChoice::Minutes(15), Some(15));

        stage.session.play(None);
        stage.until_playing(0, 0);
        stage.forward(120_000);
        until_timer(&stage, SleepChoice::Minutes(15), Some(13));
        stage.session.pause();
        stage.forward(3_600_000);
        stage.session.play(Some(place(0, 0)));
        // With two minutes gone, the 13:20 of it are over 20 seconds after the timer is. The silence
        // after a sentence belongs to it.
        stage.until_playing(0, 0);
        stage.forward(800_050);
        let seen = until_timer(&stage, SleepChoice::Off, None);
        let paused = seen.iter().rev().find_map(|event| match event {
            Event::Playback(playback) => Some(playback.clone()),
            _ => None,
        });
        let spoken = Spoken { place: place(0, 1), position_ms: 0, duration_ms: 0, words: Vec::new() };
        assert_eq!(paused, Some(Playback::Paused(spoken)));
        id
    };
    let stage = stage(&folder);
    assert_eq!(stage.session.view(id, None).unwrap().sentence, 1);
    assert_eq!(stage.session.sleep_timer().choice, SleepChoice::Off, "it is not for the next evening");
}

#[test]
fn the_reading_pauses_at_the_end_of_the_chapter_and_goes_on_from_there_in_the_morning() {
    let folder = Folder::new("sleep-chapter");
    let stage = stage(&folder);
    let id = add_book(&stage, "Book", &["One. Two.", "", "Three. Four."]);
    stage.session.open(id).unwrap();
    stage.session.set_sleep_timer(SleepChoice::EndOfChapter).unwrap();
    stage.session.play(None);
    until_timer(&stage, SleepChoice::EndOfChapter, None);
    stage.until_playing(0, 0);
    stage.end_sentence(2);
    stage.until_playing(0, 1);
    stage.end_sentence(2);
    let seen = until_timer(&stage, SleepChoice::Off, None);
    assert!(!seen.iter().any(|event| matches!(event, Event::Playback(Playback::Playing(_)))), "{seen:?}");
    assert!(matches!(stage.session.playback(), Playback::Paused(_)));
    assert_eq!(stage.session.view(id, None).unwrap().chapter, 2);

    stage.session.play(None);
    stage.until_playing(2, 0);
}

#[test]
fn the_sleep_timer_takes_only_what_the_window_offers() {
    let folder = Folder::new("sleep-refused");
    let stage = stage(&folder);
    for minutes in [0, 7, u32::MAX] {
        assert!(stage.session.set_sleep_timer(SleepChoice::Minutes(minutes)).is_err());
    }
    assert_eq!(stage.session.sleep_timer().choice, SleepChoice::Off);
}

#[test]
fn the_licences_are_the_files_that_come_with_the_app_one_after_another() {
    let folder = Folder::new("licences");
    let stage = stage(&folder);
    let missing = stage.session.licences().unwrap_err();
    assert!(missing.detail.contains("licences.txt"), "{missing}");
    std::fs::write(folder.path().join("licences.txt"), "Read Aloud\n").unwrap();
    // As Microsoft writes: the ends of lines of Windows, and a letter of its old alphabet.
    std::fs::write(folder.path().join("more.txt"), b"ONNX\r\nRuntime \xA9").unwrap();
    assert_eq!(stage.session.licences().unwrap(), "Read Aloud\n\n\nONNX\nRuntime \u{fffd}");
}

/// What the installers carry and the app shows.
#[test]
fn the_licences_begin_with_what_the_lgpl_asks_for() {
    let text = include_str!("../../resources/licences.txt");
    let first: String = text.chars().take(1500).collect();
    assert!(first.contains("Read Aloud uses LAME"));
    assert!(first.contains("GNU Lesser General Public License, version 3"));
    assert!(text.contains("END OF TERMS AND CONDITIONS"));
}

fn own(word: &str, said: &str) -> OwnWord {
    OwnWord { word: word.to_string(), said: said.to_string() }
}

#[test]
fn a_word_is_said_as_the_person_wants_it_also_at_the_next_start() {
    let folder = Folder::new("words");
    {
        let stage = stage(&folder);
        assert_eq!(stage.session.own_words().unwrap(), []);
        stage.session.set_own_word(" Saoirse ", "SUR-sha", None).unwrap();
        stage.session.set_own_word("Nguyn", "win", None).unwrap();
        stage.session.set_own_word("Nguyen", "win", Some("Nguyn")).unwrap();
        let words = [own("Nguyen", "win"), own("Saoirse", "SUR-sha")];
        stage.until("the list", |event| matches!(event, Event::OwnWords(list) if *list == words));
        assert_eq!(stage.session.own_words().unwrap(), words);
    }
    let stage = stage(&folder);
    assert_eq!(stage.session.manner("Mr. Nguyen spoke."), "Nguyen\twin\n");
    assert_eq!(stage.session.manner("Nobody spoke."), "");
    stage.session.forget_own_word("Nguyen").unwrap();
    assert_eq!(stage.session.manner("Mr. Nguyen spoke."), "");
    assert_eq!(stage.session.own_words().unwrap(), [own("Saoirse", "SUR-sha")]);
}

#[test]
fn what_is_no_word_or_cannot_be_said_is_refused_with_the_reason() {
    let folder = Folder::new("words-refused");
    let stage = stage(&folder);
    for (word, said, kind) in [
        ("", "win", ProblemKind::NoWord),
        ("?!", "win", ProblemKind::NoWord),
        ("Nguyen", " ", ProblemKind::NoSpelling),
        ("Nguyen", "\u{30a6}\u{30a3}\u{30f3}", ProblemKind::NoSpelling),
        ("Nguyen", &"win ".repeat(40), ProblemKind::Other),
    ] {
        assert_eq!(stage.session.set_own_word(word, said, None).unwrap_err().kind, kind, "{word} {said}");
    }
    assert_eq!(stage.session.hear_spelled("123").unwrap_err().kind, ProblemKind::NoSpelling);
    assert_eq!(stage.session.own_words().unwrap(), []);
}

#[test]
fn a_sentence_that_is_heard_is_said_again_when_a_word_in_it_is_said_otherwise() {
    let folder = Folder::new("words-now");
    let stage = stage(&folder);
    let id = stage.session.add_text("Ruth came. One. Two.".to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    stage.wait("what comes next", |stage| stage.engine.said().len() == 3);
    stage.forward(3000);
    stage.session.set_own_word("Nobody", "no-body", None).unwrap();
    stage.session.set_own_word("Ruth", "rooth", None).unwrap();
    stage.wait("the sentence again", |stage| stage.engine.said().len() == 6);
    assert_eq!(stage.engine.said(), ["Ruth came.", "One.", "Two.", "Ruth came.", "One.", "Two."]);
    let seen = stage.until_playing(0, 0);
    let Some(Event::Playback(Playback::Playing(heard))) = seen.last() else { unreachable!() };
    assert_eq!(heard.position_ms, 0);
}

#[test]
fn a_spelling_is_heard_before_it_is_kept_and_what_is_read_pauses_for_it() {
    let folder = Folder::new("words-hear");
    let stage = stage(&folder);
    let id = stage.session.add_text("One. Two.".to_string(), None).unwrap().id;
    stage.session.open(id).unwrap();
    stage.session.play(None);
    stage.until_playing(0, 0);
    stage.session.hear_spelled("SUR-sha").unwrap();
    let seen = stage.until("it to sound", |event| *event == Event::Sample(Some("SUR-sha".to_string())));
    assert!(seen.iter().any(|event| matches!(event, Event::Playback(Playback::Paused(_)))));
    assert_eq!(stage.session.own_words().unwrap(), []);
    stage.session.stop_sample();
    stage.until("it to end", |event| *event == Event::Sample(None));
}

#[test]
fn nothing_can_be_heard_before_the_voices_are_there_and_a_word_can_be_kept() {
    let folder = Folder::new("words-early");
    let stage = stage_without_voices(&folder);
    assert_eq!(stage.session.hear_spelled("win").unwrap_err().kind, ProblemKind::Other);
    stage.session.set_own_word("Nguyen", "win", None).unwrap();
    assert_eq!(stage.session.own_words().unwrap(), [own("Nguyen", "win")]);
}
