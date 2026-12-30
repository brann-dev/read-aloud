use std::fs::File;

use readaloud_core::speech::{
    Piece, Speaking, SpeechEngine, SpeechError, Speed, Utterance, Voice, speak_unless_stopped,
};
use readaloud_library::{Arrival, Chapter, Contents, Kind};

use super::*;
use crate::contract::{Playback, ProblemKind, SavingState as Told};
use crate::testing::{Folder, Stage, stage_without_voices};

/// Speaks a sentence in a hundredth of a second for every letter, and notes who said what. It
/// can be held at a sentence, and stays in the middle of it until it is let go or stopped.
#[derive(Default)]
struct Speaker {
    state: Mutex<Said>,
    changed: Condvar,
}

#[derive(Default)]
struct Said {
    begun: Vec<(String, String)>,
    whole: Vec<(String, String)>,
    held_at: Option<&'static str>,
}

const PATIENCE: Duration = Duration::from_secs(20);

impl Speaker {
    fn hold_at(&self, sentence: &'static str) {
        self.state.lock().unwrap().held_at = Some(sentence);
    }

    fn let_go(&self) {
        self.state.lock().unwrap().held_at = None;
        self.changed.notify_all();
    }

    /// Waits until this sentence has been begun so many times.
    fn until_begun(&self, sentence: &str, times: usize) {
        let count = |said: &Said| said.begun.iter().filter(|(_, text)| text == sentence).count();
        let state = self.state.lock().unwrap();
        let waited = self.changed.wait_timeout_while(state, PATIENCE, |said| count(said) < times).unwrap();
        assert!(!waited.1.timed_out(), "{sentence} was not begun {times} times: {:?}", waited.0.begun);
    }

    fn whole(&self) -> Vec<(String, String)> {
        self.state.lock().unwrap().whole.clone()
    }

    fn sentences(&self) -> Vec<String> {
        self.whole().into_iter().map(|(_, text)| text).collect()
    }
}

/// The speaker as the engine that the app is given, and the words that a person wants said in
/// their way.
struct Engine(Arc<Speaker>, Arc<OwnWords>);

impl SpeechEngine for Engine {
    fn id(&self) -> &str {
        "fake"
    }
    fn sample_rate(&self) -> u32 {
        24_000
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
        voice: &str,
        speed: Speed,
    ) -> Result<Box<dyn Speaking + 'a>, SpeechError> {
        let (text, voice) = (text.to_string(), voice.to_string());
        Ok(Box::new(Sentence { speaker: self.0.clone(), text, voice, speed, said: false }))
    }
    fn manner(&self, text: &str) -> String {
        self.1.manner(text)
    }
}

struct Sentence {
    speaker: Arc<Speaker>,
    text: String,
    voice: String,
    speed: Speed,
    said: bool,
}

impl Speaking for Sentence {
    fn next(&mut self, _patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if std::mem::replace(&mut self.said, true) {
            return Ok(None);
        }
        let Self { speaker, text, voice, speed, .. } = self;
        let (text, voice, speed) = (text.as_str(), voice.as_str(), *speed);
        assert_eq!(speed, Speed::NORMAL, "whatever the speed of listening is");
        let waking = speaker.clone();
        let end = move || {
            drop(waking.state.lock().unwrap());
            waking.changed.notify_all();
        };
        let work = || {
            let mut state = speaker.state.lock().unwrap();
            state.begun.push((voice.to_string(), text.to_string()));
            speaker.changed.notify_all();
            let held = |said: &mut Said| said.held_at == Some(text) && !stop.is_asked();
            let mut state = speaker.changed.wait_while(state, held).unwrap();
            if stop.is_asked() {
                return Err(SpeechError::Stopped);
            }
            if text.starts_with("Fail") {
                return Err(SpeechError::Model("made up".to_string()));
            }
            state.whole.push((voice.to_string(), text.to_string()));
            Ok(())
        };
        stop.during(end, work).ok_or(SpeechError::Stopped)??;
        let samples = vec![0.1; text.len() * 240];
        let utterance = Utterance { samples, sample_rate: 24_000, words: Vec::new(), skipped: Vec::new() };
        Ok(Some(Piece { utterance, rest_ms: None }))
    }
}

/// The app with a folder for what is saved.
struct Desk {
    stage: Stage,
    speaker: Arc<Speaker>,
    music: PathBuf,
}

impl std::ops::Deref for Desk {
    type Target = Stage;
    fn deref(&self) -> &Stage {
        &self.stage
    }
}

fn desk_without_voices(folder: &Folder) -> Desk {
    let music = folder.path().join("Music");
    std::fs::create_dir_all(&music).unwrap();
    let stage = stage_without_voices(folder);
    stage.session.set_save_folder(music.clone()).unwrap();
    Desk { stage, speaker: Arc::default(), music }
}

fn desk(folder: &Folder) -> Desk {
    let desk = desk_without_voices(folder);
    desk.session.set_engine(Arc::new(Engine(desk.speaker.clone(), desk.session.words_as_spoken())));
    desk
}

fn contents(chapters: &[&str]) -> Contents {
    let chapters = (chapters.iter())
        .map(|text| Chapter {
            title: None,
            text: (*text).to_string(),
            headings: Vec::new(),
            estimated_ms: crate::opened::estimated_ms(text),
        })
        .collect();
    Contents { chapters, author: Some("A. Writer".to_string()), ..Contents::default() }
}

impl Desk {
    fn add(&self, title: &str, chapters: &[&str]) -> DocumentId {
        let arrival = Arrival { title: title.to_string(), kind: Kind::Epub, source: None, origin: None };
        self.session.shelf().change(|library| library.add(&arrival, &contents(chapters))).unwrap().id
    }

    fn told(&self, id: DocumentId) -> Option<contract::Saving> {
        self.session.savings().list().into_iter().find(|saving| saving.id == id)
    }

    fn state(&self, id: DocumentId) -> Told {
        self.told(id).expect("it is in the list").state
    }

    fn until_saved(&self, id: DocumentId) {
        self.wait("the files", |_| matches!(self.state(id), Told::Finished { .. }));
    }

    fn until_failed(&self, id: DocumentId) -> Problem {
        self.wait("the failure", |_| matches!(self.state(id), Told::Failed { .. }));
        let Told::Failed { problem } = self.state(id) else { panic!("it has failed") };
        problem
    }

    /// What is in the folder of a document, or in the one that everything is saved in.
    fn files(&self, name: &str) -> Vec<String> {
        let Ok(files) = std::fs::read_dir(self.music.join(name)) else { return Vec::new() };
        let mut names: Vec<String> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != ".read-aloud.json")
            .collect();
        names.sort();
        names
    }
}

const THREE: [&str; 3] = ["One. Two.", "Three. Four.", "Five."];

#[test]
fn a_book_becomes_a_folder_with_a_file_for_each_chapter_and_the_window_is_told_how_far_it_is() {
    let folder = Folder::new("saving-book");
    let desk = desk(&folder);
    let id = desk.add("Book", &THREE);
    desk.session.begin_saving(id).unwrap();
    desk.until_saved(id);
    assert_eq!(desk.files("Book"), ["01 Chapter 1.mp3", "02 Chapter 2.mp3", "03 Chapter 3.mp3"]);
    assert_eq!(desk.speaker.sentences(), ["One.", "Two.", "Three.", "Four.", "Five."]);
    // A hundredth of a second for a letter, and the silence before each new chapter.
    let Told::Finished { audio_ms } = desk.state(id) else { panic!("it is saved") };
    assert_eq!(audio_ms, 10 * (4 + 4 + 6 + 5 + 5) + 2 * 1200);
    assert_eq!(desk.session.savings().path(id), Some(desk.music.join("Book")));

    let is_end = |event: &Event| matches!(event, Event::Savings(list) if matches!(list[0].state, Told::Finished { .. }));
    let seen = desk.until("the end", is_end);
    let told: Vec<_> = (seen.into_iter())
        .filter_map(|event| if let Event::Savings(mut list) = event { Some(list.remove(0)) } else { None })
        .collect();
    assert_eq!((&told[0].state, told[0].title.as_str(), told[0].chapters), (&Told::Waiting, "Book", 3));
    let chapters: Vec<(usize, usize)> = (told.iter())
        .filter_map(|saving| match saving.state {
            Told::Running { chapter, whole_ms, done_ms, .. } if whole_ms > 0 => {
                assert!(done_ms < whole_ms);
                Some((chapter, saving.done))
            }
            _ => None,
        })
        .collect();
    assert_eq!(chapters, [(0, 0), (1, 1), (2, 2)], "the chapter it is at, and how many are whole");
}

#[test]
fn a_text_without_chapters_becomes_one_file() {
    let folder = Folder::new("saving-text");
    let desk = desk(&folder);
    let id = desk.session.add_text("The Kettle\n\nIt whistled.".to_string(), None).unwrap().id;
    desk.session.begin_saving(id).unwrap();
    desk.until_saved(id);
    assert_eq!(desk.files(""), ["The Kettle.mp3"]);
    assert_eq!(desk.session.savings().path(id), Some(desk.music.join("The Kettle.mp3")));
}

#[test]
fn a_chapter_without_words_becomes_no_file_and_one_that_cannot_be_said_is_a_moment_of_silence() {
    let folder = Folder::new("saving-empty");
    let desk = desk(&folder);
    let id = desk.add("Book", &["One.", "", "* * *", "Fail once.", "Two."]);
    desk.session.begin_saving(id).unwrap();
    desk.until_saved(id);
    assert_eq!(desk.files("Book").len(), 3);
    let Told::Finished { audio_ms } = desk.state(id) else { panic!("it is saved") };
    assert_eq!(audio_ms, 40 + 1200 + 1000 + 40);
}

#[test]
fn it_keeps_the_voice_it_began_with_and_is_read_at_normal_speed() {
    let folder = Folder::new("saving-voice");
    let desk = desk(&folder);
    desk.session.set_speed(2.0).unwrap();
    let id = desk.add("Book", &THREE);
    desk.speaker.hold_at("Three.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Three.", 1);
    desk.session.set_voice("bf_emma").unwrap();
    desk.speaker.let_go();
    desk.until_saved(id);
    assert!(desk.speaker.whole().iter().all(|(voice, _)| voice == "af_heart"));
}

#[test]
fn stopping_keeps_the_chapters_that_are_whole_and_carrying_on_says_nothing_twice() {
    let folder = Folder::new("saving-stop");
    let desk = desk(&folder);
    let id = desk.add("Book", &THREE);
    desk.speaker.hold_at("Four.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Four.", 1);
    desk.session.savings().stop(id);
    assert_eq!(desk.state(id), Told::Stopped, "at once, whatever the thread is at");
    desk.wait("the unfinished file to go", |_| desk.files("Book") == ["01 Chapter 1.mp3"]);
    assert_eq!(desk.told(id).unwrap().done, 1);

    desk.speaker.let_go();
    desk.session.savings().carry_on(id).unwrap();
    desk.until_saved(id);
    assert_eq!(desk.files("Book").len(), 3);
    // "Three." was said before the stop, in a chapter that was not whole.
    assert_eq!(desk.speaker.sentences(), ["One.", "Two.", "Three.", "Four.", "Five."]);
}

#[test]
fn one_is_saved_after_the_other_in_the_order_they_were_asked_for() {
    let folder = Folder::new("saving-line");
    let desk = desk(&folder);
    let (first, second) = (desk.add("First", &["One."]), desk.add("Second", &["Two."]));
    let third = desk.add("Third", &["Three."]);
    desk.speaker.hold_at("One.");
    for id in [first, second, third] {
        desk.session.begin_saving(id).unwrap();
    }
    desk.speaker.until_begun("One.", 1);
    assert_eq!((desk.state(second), desk.state(third)), (Told::Waiting, Told::Waiting));
    // Asked for twice it is still there once, and at its place.
    desk.session.begin_saving(second).unwrap();
    desk.session.savings().stop(second);
    desk.speaker.let_go();
    desk.until_saved(third);
    assert_eq!(desk.speaker.sentences(), ["One.", "Three."]);
    assert_eq!(desk.state(second), Told::Stopped);
    desk.session.savings().carry_on(second).unwrap();
    desk.until_saved(second);
}

#[test]
fn what_was_under_way_when_the_app_was_closed_carries_on_at_the_next_start() {
    let folder = Folder::new("saving-restart");
    let (id, waiting, stopped);
    {
        let desk = desk(&folder);
        (id, waiting) = (desk.add("Book", &THREE), desk.add("Waiting", &["Six."]));
        stopped = desk.add("Stopped", &["Seven."]);
        desk.speaker.hold_at("Four.");
        for id in [id, waiting, stopped] {
            desk.session.begin_saving(id).unwrap();
        }
        desk.session.savings().stop(stopped);
        desk.speaker.until_begun("Four.", 1);
        // Somebody calls it something else meanwhile. Its files keep their name.
        desk.session.rename(id, "Another name").unwrap();
        desk.session.close();
        assert_eq!(desk.files("Book"), ["01 Chapter 1.mp3"], "and nothing that is not whole");
    }
    let desk = desk_without_voices(&folder);
    assert_eq!((desk.state(id), desk.told(id).unwrap().done), (Told::Waiting, 1));
    desk.session.set_voice("bf_emma").unwrap();
    desk.session.set_engine(Arc::new(Engine(desk.speaker.clone(), desk.session.words_as_spoken())));
    desk.until_saved(waiting);
    assert_eq!(desk.files("Book").len(), 3);
    assert_eq!(desk.state(stopped), Told::Stopped);
    let said = |text: &str| ("af_heart".to_string(), text.to_string());
    assert_eq!(desk.speaker.whole(), ["Four.", "Five.", "Six."].map(said), "in the voice it began with");
    // What is saved stays in the list, until it is taken off it.
    desk.session.savings().dismiss(id);
    drop(desk);
    let desk = desk_without_voices(&folder);
    assert_eq!(desk.told(id), None);
    assert!(matches!(desk.state(waiting), Told::Finished { .. }));
}

#[test]
fn it_can_be_asked_for_before_the_voices_are_there() {
    let folder = Folder::new("saving-early");
    let desk = desk_without_voices(&folder);
    let id = desk.add("Book", &THREE);
    let plan = desk.session.saving_plan(id).unwrap();
    assert_eq!((plan.chapters, plan.takes_ms, plan.problem), (3, None, None));
    desk.session.begin_saving(id).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(desk.state(id), Told::Waiting);
    desk.session.set_engine(Arc::new(Engine(desk.speaker.clone(), desk.session.words_as_spoken())));
    desk.until_saved(id);
}

#[test]
fn listening_comes_first() {
    let folder = Folder::new("saving-listening");
    let desk = desk(&folder);
    let id = desk.add("Book", &THREE);
    let heard = desk.session.add_text("Hello. Again.".to_string(), None).unwrap().id;
    desk.speaker.hold_at("Two.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Two.", 1);
    desk.session.open(heard).unwrap();
    // The engine is in the middle of a sentence for the files, and never comes to its end.
    desk.session.play(None);
    desk.until_playing(0, 0);
    assert!(matches!(desk.session.playback(), Playback::Playing(_)));
    assert_eq!(desk.speaker.sentences()[..2], ["One.", "Hello."]);
    desk.speaker.until_begun("Two.", 2);
    desk.speaker.let_go();
    desk.until_saved(id);
    let said = desk.speaker.sentences();
    assert_eq!(said.iter().filter(|text| *text == "Two.").count(), 1);
}

#[test]
fn the_plan_says_what_is_made_and_what_is_there_already() {
    let folder = Folder::new("saving-plan");
    let desk = desk(&folder);
    let id = desk.add("Book: A Life?", &THREE);
    let plan = desk.session.saving_plan(id).unwrap();
    assert_eq!(plan.folder.name, "Music");
    assert_eq!(plan.folder.path, desk.music.display().to_string());
    assert_eq!((plan.name.as_str(), plan.chapters, plan.there), ("Book A Life", 3, 0));
    assert_eq!((plan.voice.as_str(), &plan.replaces, &plan.problem), ("af_heart", &None, &None));
    assert_eq!(plan.bytes, plan.estimated_ms * 12);
    assert!(desk.files("").is_empty(), "nothing is written by looking");

    desk.speaker.hold_at("Four.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Four.", 1);
    desk.session.savings().stop(id);
    desk.speaker.let_go();
    desk.wait("the first chapter alone", |_| desk.files("Book A Life").len() == 1);
    assert_eq!(desk.session.saving_plan(id).unwrap().there, 1);

    desk.session.set_voice("bf_emma").unwrap();
    let plan = desk.session.saving_plan(id).unwrap();
    assert_eq!(plan.there, 0);
    assert_eq!(
        plan.replaces,
        Some(Replaced { files: 1, voices: vec!["af_heart".to_string()], levels: vec!["standard"] })
    );
    desk.session.begin_saving(id).unwrap();
    desk.until_saved(id);
    let plan = desk.session.saving_plan(id).unwrap();
    assert_eq!((plan.there, plan.replaces), (3, None));
}

#[test]
fn a_word_that_is_said_otherwise_is_so_in_the_chapters_that_have_it_and_no_other_is_made_again() {
    let folder = Folder::new("saving-words");
    let desk = desk(&folder);
    let id = desk.add("Book", &["Ruth came. Two.", "Three.", "Four. Ruth left."]);
    desk.speaker.hold_at("Four.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Four.", 1);
    let second = desk.music.join("Book/02 Chapter 2.mp3");
    let made = second.metadata().unwrap().modified().unwrap();
    // In the middle of the third chapter: the first is whole, and has the word in it.
    desk.session.set_own_word("Ruth", "rooth", None).unwrap();
    desk.speaker.let_go();
    desk.until_saved(id);
    assert_eq!(second.metadata().unwrap().modified().unwrap(), made, "nobody touched it");
    let sentences = desk.speaker.sentences();
    let times = |sentence: &str| sentences.iter().filter(|said| *said == sentence).count();
    assert_eq!(["Ruth came.", "Two.", "Three.", "Four.", "Ruth left."].map(times), [2, 1, 1, 1, 1]);

    // When all of it is there it stays as it is until somebody asks for it again.
    desk.session.set_own_word("Ruth", "ruth", None).unwrap();
    assert!(matches!(desk.state(id), Told::Finished { .. }));
    let plan = desk.session.saving_plan(id).unwrap();
    assert_eq!((plan.chapters, plan.there), (3, 1));
    assert_eq!(
        plan.replaces,
        Some(Replaced { files: 2, voices: vec!["af_heart".to_string()], levels: vec!["standard"] })
    );
    desk.session.forget_own_word("Ruth").unwrap();
    desk.session.set_own_word("Ruth", "rooth", None).unwrap();
    assert_eq!(desk.session.saving_plan(id).unwrap().there, 3, "as it was when they were made");
}

#[test]
fn how_long_it_takes_is_said_once_the_computer_has_been_heard_to_speak() {
    let folder = Folder::new("saving-pace");
    let desk = desk(&folder);
    // Each of them another one: what was said once is not said again.
    let long: String = (0..40).map(|n| format!("Sentence {n} is long enough to tell something. ")).collect();
    let id = desk.add("Book", &[&long, "One."]);
    assert_eq!(desk.session.saving_plan(id).unwrap().takes_ms, None);
    desk.session.begin_saving(id).unwrap();
    desk.until_saved(id);
    let other = desk.add("Other", &[&long]);
    assert!(desk.session.saving_plan(other).unwrap().takes_ms.is_some());
}

#[test]
fn what_is_in_the_way_is_said_before_anything_is_done() {
    let folder = Folder::new("saving-taken");
    let desk = desk(&folder);
    let id = desk.add("Book", &THREE);
    std::fs::create_dir(desk.music.join("Book")).unwrap();
    std::fs::write(desk.music.join("Book").join("letter.odt"), "x").unwrap();
    let plan = desk.session.saving_plan(id).unwrap();
    assert_eq!(plan.problem.map(|problem| problem.kind), Some(ProblemKind::NameTaken));
    assert_eq!(plan.name, "Book");
    assert_eq!(desk.session.begin_saving(id).unwrap_err().kind, ProblemKind::NameTaken);
    assert!(desk.session.savings().list().is_empty());
    assert_eq!(desk.files("Book"), ["letter.odt"]);
}

#[test]
fn a_folder_that_was_on_a_disk_that_is_gone_is_not_offered_again() {
    let folder = Folder::new("saving-gone");
    let desk = desk(&folder);
    let id = desk.add("Book", &THREE);
    let stick = folder.path().join("stick");
    std::fs::create_dir(&stick).unwrap();
    desk.session.set_save_folder(stick.clone()).unwrap();
    assert_eq!(desk.session.saving_plan(id).unwrap().folder.name, "stick");

    desk.speaker.hold_at("Four.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Four.", 1);
    std::fs::remove_dir_all(&stick).unwrap();
    desk.speaker.let_go();
    assert_eq!(desk.until_failed(id).kind, ProblemKind::FolderGone);
    assert_eq!(desk.session.save_folder(), folder.path(), "the first folder for music that is there");
    // It is tried again where it was, and says the same until the stick is back.
    desk.session.savings().carry_on(id).unwrap();
    assert_eq!(desk.until_failed(id).kind, ProblemKind::FolderGone);
    std::fs::create_dir(&stick).unwrap();
    desk.session.savings().carry_on(id).unwrap();
    desk.until_saved(id);
    assert!(stick.join("Book").join("03 Chapter 3.mp3").is_file());
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_in_is_a_failure_and_the_next_one_goes_on() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = Folder::new("saving-locked");
    let desk = desk(&folder);
    let (id, next) = (desk.add("Book", &THREE), desk.add("Next", &["Six."]));
    let allow = |mode| std::fs::set_permissions(&desk.music, std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o555);
    desk.session.begin_saving(id).unwrap();
    assert_eq!(desk.until_failed(id).kind, ProblemKind::FolderLocked);
    allow(0o755);
    desk.session.begin_saving(next).unwrap();
    desk.until_saved(next);
}

#[test]
fn when_nothing_can_be_said_any_more_it_fails_and_says_why() {
    let folder = Folder::new("saving-speechless");
    let desk = desk(&folder);
    let id = desk.add("Book", &["One.", "Fail. Fail. Fail."]);
    desk.session.begin_saving(id).unwrap();
    let problem = desk.until_failed(id);
    assert_eq!(problem.kind, ProblemKind::Other);
    assert!(problem.detail.contains("made up"), "{}", problem.detail);
    assert_eq!(desk.files("Book"), ["01 Chapter 1.mp3"]);
}

#[test]
fn a_document_that_is_removed_is_not_saved_any_further() {
    let folder = Folder::new("saving-remove");
    let desk = desk(&folder);
    let (id, next) = (desk.add("Book", &THREE), desk.add("Next", &["Six."]));
    desk.speaker.hold_at("Four.");
    desk.session.begin_saving(id).unwrap();
    desk.speaker.until_begun("Four.", 1);
    desk.session.remove(id).unwrap();
    assert!(desk.session.savings().list().is_empty());
    desk.session.begin_saving(next).unwrap();
    desk.until_saved(next);
    assert_eq!(desk.files("Book"), ["01 Chapter 1.mp3"], "what was whole is the person's");
    assert!(desk.session.begin_saving(id).is_err());
}

#[test]
fn of_two_copies_of_the_app_one_saves_at_a_time() {
    let folder = Folder::new("saving-twice");
    let desk = desk(&folder);
    let id = desk.add("Book", &THREE);
    // As the other copy does while it is saving.
    let other = File::create(folder.path().join("saving.lock")).unwrap();
    other.lock().unwrap();
    desk.session.begin_saving(id).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(desk.state(id), Told::Waiting);
    assert!(desk.files("").is_empty());
    drop(other);
    desk.until_saved(id);
    // It lets go of it again when there is nothing left to do.
    let other = File::open(folder.path().join("saving.lock")).unwrap();
    desk.wait("the lock to be free", |_| other.try_lock().is_ok());
}

/// Not a test but a measurement, with the real voices and nothing heard:
/// `READALOUD_MODELS=FOLDER READALOUD_ONNXRUNTIME=FILE cargo test --release -p readaloud-app --lib
/// -- --ignored --nocapture how_soon`. What came out is in docs/results/export.md.
#[test]
#[ignore = "needs the voices, and measures"]
fn how_soon_play_sounds_while_something_is_saved() {
    use crate::contract::{Place, Setup};
    use crate::session::{Places, Session};
    use crate::shelf::LibraryPlace;
    use readaloud_core::levels;
    use readaloud_player::Silent;
    use std::sync::mpsc::channel;

    const ROUNDS: u32 = 15;
    let folder = Folder::new("saving-measured");
    let from = |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")));
    let places = Places {
        voices: from("READALOUD_MODELS"),
        runtime: from("READALOUD_ONNXRUNTIME"),
        samples: folder.path().join("no-samples"),
        licences: Vec::new(),
        settings: folder.path().join("settings.json"),
        waiting: folder.path().join("waiting"),
        speech: folder.path().join("speech"),
        saving: folder.path().join("saving.lock"),
        music: vec![folder.path().to_path_buf()],
        library: LibraryPlace::Memory,
    };
    let (tell, events) = channel();
    let tell = Mutex::new(tell);
    let tell: Tell = Arc::new(move |event| drop(tell.lock().unwrap().send(event)));
    let session =
        Session::start_with(places, levels::all(), tell, || Ok(Box::new(Silent::new(1.0)))).unwrap();
    while session.setup() != Setup::Ready {
        std::thread::sleep(Duration::from_millis(50));
    }
    let story = include_str!("../story.txt");
    let heard = session.add_text(story.to_string(), None).unwrap().id;
    // Long enough not to end before the measuring does, and no sentence twice.
    let book: String = (0..200).map(|n| story.replace(". ", &format!(", {n}. "))).collect();
    let saved = session.add_text(book, Some("Book")).unwrap().id;
    session.begin_saving(saved).unwrap();
    let savings = session.savings();

    let until_playing = |sentence: usize| {
        let pressed = Instant::now();
        session.play(Some(Place { chapter: 0, sentence }));
        loop {
            match events.recv_timeout(PATIENCE).unwrap() {
                Event::Playback(Playback::Playing(spoken)) if spoken.place.sentence == sentence => {
                    return pressed.elapsed();
                }
                _ => {}
            }
        }
    };
    // Turn and turn about, so that whatever else this computer does falls on both.
    let mut waits: [[Vec<Duration>; 2]; 2] = Default::default();
    for round in 0..2 * ROUNDS {
        let saves = round % 2 == 1;
        if saves {
            savings.carry_on(saved).unwrap()
        } else {
            savings.stop(saved)
        }
        // It is opened anew: nothing is made ready, and nothing is being made.
        session.open(heard).unwrap();
        // At another moment of the sentence that is being saved each time.
        std::thread::sleep(Duration::from_millis(2500 + u64::from(round) * 137));
        waits[usize::from(saves)][0].push(until_playing(3));
        // And on to another sentence while those after the first are being made ready.
        std::thread::sleep(Duration::from_millis(100));
        waits[usize::from(saves)][1].push(until_playing(9));
        session.pause();
    }
    for (what, waits) in ["nothing is saved", "something is saved"].into_iter().zip(&mut waits) {
        for (which, waits) in ["Play", "a jump"].into_iter().zip(waits) {
            waits.sort();
            println!(
                "{what}, {which}: median {:?}, longest {:?}",
                waits[waits.len() / 2],
                waits[waits.len() - 1]
            );
        }
    }
    savings.carry_on(saved).unwrap();
    std::thread::sleep(Duration::from_secs(5));
    let done = || match session.savings().list()[0].state {
        Told::Running { done_ms, left_ms, .. } => (done_ms, left_ms),
        _ => panic!("it is under way"),
    };
    let speed = |what: &str| {
        let (before, begun) = (done().0, Instant::now());
        std::thread::sleep(Duration::from_secs(60));
        let made = done().0 - before;
        println!("{what}: {:.1} s of the book in a second", made as f64 / begun.elapsed().as_millis() as f64);
    };
    speed("alone");
    session.play(None);
    // The sentences ahead of the listener are made first.
    std::thread::sleep(Duration::from_secs(30));
    speed("while somebody listens");
}
