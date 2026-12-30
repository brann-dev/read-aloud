use std::path::Path;

use readaloud_core::levels::BETTER;
use readaloud_core::speech::{Lacks, kokoro};
use readaloud_voices::CardKind;
use sha2::{Digest as _, Sha256};

use crate::contract::{Place, Playback, Quality as Told, SavingState as Saved, Setup};
use crate::testing::{Fake, Folder, Shop, Stage, level, stage_with_cards};

use super::*;

pub(crate) const FILE: &[u8] = b"this is how a better voice speaks";
const LONG_MS: u64 = 10_000_000;
const STANDARD_FILE: &[u8] = b"standard.";

/// Two levels on a computer that has the standard one: its engine calls itself "fake", and that of
/// the better one "fine". The better one's file is what the shop has.
pub(crate) struct Desk {
    pub stage: Stage,
    shop: Shop,
    standard: Arc<Fake>,
    better: Arc<Fake>,
}

impl std::ops::Deref for Desk {
    type Target = Stage;
    fn deref(&self) -> &Stage {
        &self.stage
    }
}

pub(crate) fn desk(folder: &Folder) -> Desk {
    desk_with(folder, |_| {})
}

fn desk_with(folder: &Folder, change: impl FnOnce(&mut Vec<Level>)) -> Desk {
    desk_with_cards(folder, change, || Ok(Vec::new()))
}

/// The better one needs a graphics card here, with 4500 MB of memory.
fn desk_on_a_card(
    folder: &Folder,
    cards: impl Fn() -> Result<Vec<Card>, WhyNot> + Send + Sync + 'static,
) -> Desk {
    desk_with_cards(folder, |levels| levels[1].needs = Needs::Card { memory_mb: 4500 }, cards)
}

fn a_card(memory_mb: u64) -> Result<Vec<Card>, WhyNot> {
    let kind = CardKind::Separate;
    Ok(vec![Card { number: 0, name: "A Card".to_string(), kind, memory_mb: Some(memory_mb), free_mb: None }])
}

fn desk_with_cards(
    folder: &Folder,
    change: impl FnOnce(&mut Vec<Level>),
    cards: impl Fn() -> Result<Vec<Card>, WhyNot> + Send + Sync + 'static,
) -> Desk {
    let shop = Shop::open(FILE);
    let standard = Arc::new(Fake::default());
    let better = Arc::new(Fake::called("fine"));
    let mut levels = vec![level(STANDARD, "fake", 1.0), level(BETTER, "fine", 1.5)];
    let asset = &mut levels[1].assets[0];
    asset.url = shop.address.clone();
    asset.sha256 = Sha256::digest(FILE).iter().map(|byte| format!("{byte:02x}")).collect();
    asset.bytes = FILE.len() as u64;
    for (level, engine) in levels.iter_mut().zip([&standard, &better]) {
        let (engine, file) = (engine.clone(), level.assets[0].file.clone());
        level.open = Arc::new(move |given: &Given<'_>| {
            let path = given.files.join(&file);
            engine.heed(given);
            match std::fs::read(&path) {
                Ok(read) if read.starts_with(b"th") || read == STANDARD_FILE => Ok(engine.clone()),
                _ => Err(SpeechError::ModelFile { path, reason: "it is damaged".to_string() }),
            }
        });
    }
    change(&mut levels);
    put(folder, "standard/voice.bin", STANDARD_FILE);
    let stage = stage_with_cards(folder, levels, Box::new(cards));
    stage.wait("the voices", |stage| stage.session.setup() == Setup::Ready);
    Desk { stage, shop, standard, better }
}

pub(crate) fn put(folder: &Folder, name: &str, bytes: &[u8]) {
    let path = folder.path().join("voices").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn has(folder: &Folder, name: &str) -> bool {
    folder.path().join("voices").join(name).exists()
}

impl Desk {
    fn state(&self) -> LevelState {
        self.session.quality().levels[1].state.clone()
    }

    fn until_using(&self, id: &str) -> Vec<Event> {
        self.until(id, |event| matches!(event, Event::Quality(quality) if quality.using == id))
    }

    /// Until this engine has spoken again, and a sentence of it plays. The window is told of it only
    /// where something has changed, and in either order with the level.
    fn until_reading_with(&self, engine: &Arc<Fake>, said: usize, sentence: usize) {
        self.wait("it to read on", |desk| {
            engine.said().len() > said
                && matches!(desk.session.playback(), Playback::Playing(spoken) if spoken.place == Place { chapter: 0, sentence })
        });
    }

    fn read(&self, text: &str) {
        let id = self.session.add_text(text.to_string(), None).unwrap().id;
        self.session.open(id).unwrap();
        self.session.play(None);
    }

    /// Has the computer take this share of the time over what it says, for hours.
    fn has_spoken(&self, engine: &Arc<Fake>, share: f64) {
        self.session.turns().note(engine.id(), LONG_MS, (LONG_MS as f64 * share) as u64);
    }
}

fn told(events: &[Event]) -> Vec<&Told> {
    (events.iter())
        .filter_map(|event| if let Event::Quality(told) = event { Some(told) } else { None })
        .collect()
}

#[test]
fn every_computer_has_the_standard_one_and_speaks_with_it() {
    let folder = Folder::new("quality-first");
    let desk = desk(&folder);
    let quality = desk.session.quality();
    assert_eq!((quality.using, quality.next, quality.go_back_to), (STANDARD, None, None));
    let shown: Vec<_> = quality.levels.iter().map(|level| (level.id, level.bytes, &level.state)).collect();
    assert_eq!(shown, [(STANDARD, 9, &LevelState::Here), (BETTER, FILE.len() as u64, &LevelState::Absent)]);
    assert!(desk.session.choose_quality("best").is_err());
    assert!(desk.session.remove_quality(STANDARD).is_err());
    assert!(has(&folder, "standard/voice.bin"));
}

#[test]
fn one_that_is_chosen_is_fetched_and_reads_on_at_the_same_sentence_and_at_the_next_start() {
    let folder = Folder::new("quality-fetch");
    {
        let desk = desk(&folder);
        desk.read("One. Two. Three.");
        desk.until_playing(0, 0);
        desk.end_sentence(2);
        desk.until_playing(0, 1);
        desk.shop.give(10);
        desk.session.choose_quality(BETTER).unwrap();
        desk.wait("a part of it", |_| matches!(desk.state(), LevelState::Fetching { .. }));
        assert_eq!((desk.session.quality().using, desk.session.quality().next), (STANDARD, Some(BETTER)));
        assert!(matches!(desk.session.playback(), Playback::Playing(_)), "the reading goes on meanwhile");
        // Pressed once more it is still fetched once.
        desk.session.choose_quality(BETTER).unwrap();
        desk.shop.give(FILE.len());
        let seen = desk.until_using(BETTER);
        assert_eq!(told(&seen).last().unwrap().next, None);
        assert_eq!(desk.shop.asked.lock().unwrap().len(), 1);
        desk.until_reading_with(&desk.better, 0, 1);
        assert!(!seen.iter().any(|event| matches!(event, Event::Playback(Playback::Paused(_)))), "{seen:?}");
        assert_eq!(desk.session.speech_id(), "fine");
        assert_eq!(desk.better.said().first().map(String::as_str), Some("Two."));
    }
    let desk = desk(&folder);
    assert_eq!(desk.session.quality().using, BETTER);
    assert!(desk.shop.asked.lock().unwrap().is_empty(), "it is here already");
    desk.session.choose_quality(STANDARD).unwrap();
    desk.until_using(STANDARD);
    assert_eq!(desk.state(), LevelState::Here, "the other one stays");
}

#[test]
fn a_paused_reading_stays_paused_at_its_sentence() {
    let folder = Folder::new("quality-paused");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    desk.read("One. Two. Three.");
    desk.until_playing(0, 0);
    desk.end_sentence(2);
    desk.until_playing(0, 1);
    desk.session.pause();
    desk.until("the pause", |event| matches!(event, Event::Playback(Playback::Paused(_))));
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    desk.wait(
        "the sentence to be left",
        |_| matches!(desk.session.playback(), Playback::Paused(spoken) if spoken.duration_ms == 0),
    );
    assert!(desk.better.said().is_empty(), "nobody has pressed Play");
    desk.session.play(None);
    desk.until_playing(0, 1);
}

#[test]
fn an_engine_that_does_not_speak_any_more_is_let_go() {
    let folder = Folder::new("quality-let-go");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    let nobody_has_it = Arc::strong_count(&desk.better);
    desk.read(&"Some words. ".repeat(20));
    desk.until_playing(0, 0);
    for _ in 0..2 {
        let said = desk.better.said().len();
        desk.session.choose_quality(BETTER).unwrap();
        desk.until_using(BETTER);
        desk.until_reading_with(&desk.better, said, 0);
        desk.session.try_quality();
        assert!(Arc::strong_count(&desk.better) > nobody_has_it);
        let said = desk.standard.said().len();
        desk.session.choose_quality(STANDARD).unwrap();
        desk.until_using(STANDARD);
        desk.until_reading_with(&desk.standard, said, 0);
        // It is hundreds of megabytes.
        desk.wait("it to be let go", |_| Arc::strong_count(&desk.better) == nobody_has_it);
    }
}

#[test]
fn what_was_stopped_is_carried_on_from_there_also_after_the_app_was_closed() {
    let folder = Folder::new("quality-stop");
    {
        let desk = desk(&folder);
        desk.shop.give(10);
        desk.session.choose_quality(BETTER).unwrap();
        let part = folder.path().join("voices/better/voice.bin.part");
        desk.wait("a part of it", |_| std::fs::metadata(&part).is_ok_and(|part| part.len() >= 10));
        // At once, also where nothing more arrives by which it would be noticed.
        desk.session.stop_quality(BETTER);
        assert_eq!(desk.state(), LevelState::Stopped { done_bytes: 10, problem: None });
        assert_eq!((desk.session.quality().using, desk.session.quality().next), (STANDARD, None));
    }
    let desk = desk(&folder);
    let LevelState::Stopped { done_bytes, problem: None } = desk.state() else {
        panic!("{:?}", desk.state())
    };
    assert_eq!(done_bytes, 10);
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    assert_eq!(*desk.shop.asked.lock().unwrap(), [done_bytes as usize]);
}

#[test]
fn one_that_cannot_be_fetched_says_why_and_the_other_speaks_on() {
    let folder = Folder::new("quality-offline");
    let desk = desk_with(&folder, |levels| levels[1].assets[0].url = "http://127.0.0.1:9/x".to_string());
    desk.session.choose_quality(BETTER).unwrap();
    let kind = |state: &LevelState| match state {
        LevelState::Stopped { problem: Some(problem), .. } => Some(problem.kind),
        _ => None,
    };
    desk.wait("the failure", |_| kind(&desk.state()).is_some());
    assert_eq!(kind(&desk.state()), Some(ProblemKind::Offline));
    assert_eq!((desk.session.quality().using, desk.session.quality().next), (STANDARD, None));
    desk.read("One.");
    desk.until_playing(0, 0);
}

#[test]
fn whoever_chooses_the_one_in_use_again_keeps_it_and_what_is_fetched_is_only_fetched() {
    let folder = Folder::new("quality-back");
    let desk = desk(&folder);
    desk.shop.give(10);
    desk.session.choose_quality(BETTER).unwrap();
    desk.session.choose_quality(STANDARD).unwrap();
    assert_eq!(desk.session.quality().next, None);
    desk.shop.give(FILE.len());
    desk.wait("the file", |_| desk.state() == LevelState::Here);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(desk.session.quality().using, STANDARD);
}

#[test]
fn removing_the_one_that_speaks_gives_its_room_back_and_the_standard_one_reads_on() {
    let folder = Folder::new("quality-remove");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    desk.read("One. Two.");
    desk.until_playing(0, 0);
    desk.session.remove_quality(BETTER).unwrap();
    assert!(!has(&folder, "better/voice.bin"));
    assert_eq!((desk.session.quality().using, desk.state()), (STANDARD, LevelState::Absent));
    desk.until_reading_with(&desk.standard, 0, 0);
    assert_eq!(desk.standard.said().first().map(String::as_str), Some("One."));
    drop(desk);
    assert_eq!(self::desk(&folder).session.quality().using, STANDARD);
}

#[test]
fn a_file_that_is_damaged_is_thrown_away_and_the_standard_one_speaks() {
    let folder = Folder::new("quality-damaged");
    let settings = serde_json::json!({ "quality": BETTER });
    std::fs::write(folder.path().join("settings.json"), settings.to_string()).unwrap();
    put(&folder, "better/voice.bin", &[b'x'; FILE.len()]);
    let desk = desk(&folder);
    assert_eq!(desk.session.quality().using, STANDARD);
    let LevelState::Stopped { done_bytes: 0, problem: Some(problem) } = desk.state() else {
        panic!("{:?}", desk.state())
    };
    assert_eq!(problem.kind, ProblemKind::Damaged);
    assert!(!has(&folder, "better/voice.bin"));
    // It can be had again.
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
}

#[test]
fn a_file_that_is_right_and_cannot_be_opened_is_not_fetched_again() {
    let folder = Folder::new("quality-memory");
    put(&folder, "better/voice.bin", FILE);
    // As where there is not enough memory for it: that is said of the file, too.
    let desk = desk_with(&folder, |levels| {
        levels[1].open = Arc::new(|given: &Given<'_>| {
            let path = given.files.join("better/voice.bin");
            Err(SpeechError::ModelFile { path, reason: "no memory".to_string() })
        });
    });
    desk.session.choose_quality(BETTER).unwrap();
    desk.wait("the failure", |_| matches!(desk.state(), LevelState::Stopped { problem: Some(_), .. }));
    let LevelState::Stopped { done_bytes, problem: Some(problem) } = desk.state() else { unreachable!() };
    assert_eq!((done_bytes, problem.kind), (FILE.len() as u64, ProblemKind::Other));
    assert!(has(&folder, "better/voice.bin"));
    assert_eq!((desk.session.quality().using, desk.session.quality().next), (STANDARD, None));
}

#[test]
fn how_a_level_suits_this_computer_is_measured_or_told_from_another() {
    let folder = Folder::new("quality-fit");
    let desk = desk(&folder);
    let fit = |level: usize| desk.session.quality().levels[level].keeps_up;
    assert_eq!((fit(0), fit(1)), (None, None));
    // With nothing to go by the computer is heard to speak, to nobody.
    desk.session.try_quality();
    desk.wait("the trial", |_| fit(0).is_some());
    assert_eq!(fit(0).map(|fit| (fit.normal, fit.measured)), Some(("well", true)));
    assert_eq!(fit(1).map(|fit| (fit.double, fit.measured)), Some(("well", false)));
    assert_eq!(desk.given(), 0, "nothing is heard of it");
    let said = desk.standard.said().len();
    desk.session.try_quality();
    assert_eq!(desk.standard.said().len(), said, "once is enough");
}

#[test]
fn a_reading_that_stops_again_and_again_offers_the_way_back_until_somebody_says_no() {
    let folder = Folder::new("quality-behind");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    desk.read(&"Some words. ".repeat(60));
    desk.until_playing(0, 0);
    let wait_once = || {
        desk.better.think(true);
        // As if it had taken long over what it has said: it says everything at once.
        desk.has_spoken(&desk.better, 1.2);
        desk.wait("it to run out", |desk| {
            desk.forward(60_000);
            matches!(desk.session.playback(), Playback::Preparing(_))
        });
        desk.better.think(false);
        desk.wait("it to go on", |desk| matches!(desk.session.playback(), Playback::Playing(_)));
    };
    let quality = || desk.session.quality().go_back_to;
    wait_once();
    assert_eq!(quality(), None, "one wait can have any reason");
    wait_once();
    desk.wait("the way back", |_| quality().is_some());
    assert_eq!(quality(), Some(STANDARD));
    desk.session.stay_with_quality();
    assert_eq!((quality(), desk.session.quality().using), (None, BETTER));
}

#[test]
fn a_word_of_the_persons_own_is_said_so_in_every_level_and_again_when_it_is_changed() {
    let folder = Folder::new("quality-words");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    desk.session.set_own_word("Ruth", "rooth", None).unwrap();
    desk.read("Ruth came. One.");
    desk.until_playing(0, 0);
    let mut said = "rooth";
    for (id, engine, other) in [(BETTER, &desk.better, "ruth"), (STANDARD, &desk.standard, "rath")] {
        let before = engine.said().len();
        desk.session.choose_quality(id).unwrap();
        desk.until_using(id);
        desk.until_reading_with(engine, before, 0);
        // It has the list that was there before it was opened, and hears of what is put into it later.
        assert_eq!(engine.manner("Ruth came."), format!("Ruth\t{said}\n"), "{id}");
        let before = engine.said().len();
        desk.session.set_own_word("Ruth", other, None).unwrap();
        assert_eq!(engine.manner("Ruth came."), format!("Ruth\t{other}\n"), "{id}");
        desk.until_reading_with(engine, before, 0);
        assert_eq!(engine.said()[before], "Ruth came.", "{id}");
        said = other;
    }
}

#[test]
fn what_is_kept_and_saved_with_a_word_said_otherwise_is_made_again_in_every_level() {
    let folder = Folder::new("quality-words-saved");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    let id = desk.session.add_text("Ruth came. One.".to_string(), Some("Book")).unwrap().id;
    for (level, engine) in [(STANDARD, &desk.standard), (BETTER, &desk.better)] {
        desk.session.choose_quality(level).unwrap();
        desk.wait("the level", |desk| desk.session.quality().using == level);
        let save = || {
            desk.session.begin_saving(id).unwrap();
            desk.wait("the file", is_saved);
        };
        let times = |sentence: &str| engine.said().iter().filter(|said| *said == sentence).count();
        let there = || desk.session.saving_plan(id).unwrap().there;
        save();
        assert_eq!((there(), times("Ruth came."), times("One.")), (1, 1, 1), "{level}");
        desk.session.set_own_word("Ruth", "rooth", None).unwrap();
        let replaced = desk.session.saving_plan(id).unwrap().replaces.unwrap();
        assert_eq!((there(), replaced.files, replaced.levels), (0, 1, vec![level]), "{level}");
        save();
        assert_eq!((there(), times("Ruth came."), times("One.")), (1, 2, 1), "{level}");
        desk.session.forget_own_word("Ruth").unwrap();
        assert_eq!(there(), 0, "{level}");
    }
}

fn is_saved(stage: &Stage) -> bool {
    matches!(stage.session.savings().list()[0].state, Saved::Finished { .. })
}

#[test]
fn a_document_is_saved_in_the_level_it_was_begun_in_and_carried_on_in_it() {
    let folder = Folder::new("quality-saving");
    put(&folder, "better/voice.bin", FILE);
    let id;
    {
        let desk = desk(&folder);
        let text = format!("{}\n\n{}", "One. Two.", "Three.");
        id = desk.session.add_text(text, Some("Book")).unwrap().id;
        desk.standard.think(true);
        desk.session.begin_saving(id).unwrap();
        desk.session.choose_quality(BETTER).unwrap();
        desk.until_using(BETTER);
        desk.standard.think(false);
        desk.wait("the file", is_saved);
        assert!(desk.better.said().is_empty());
        assert!(!desk.standard.said().is_empty());

        // The same once more would be another one, and it is said which.
        let plan = desk.session.saving_plan(id).unwrap();
        let replaced = plan.replaces.unwrap();
        assert_eq!((plan.level, plan.there, replaced.files), (BETTER, 0, 1));
        assert_eq!((replaced.voices, replaced.levels), (vec!["af_heart".to_string()], vec![STANDARD]));
        desk.better.think(true);
        desk.session.begin_saving(id).unwrap();
        desk.wait("a sentence to be begun", |_| !desk.better.said().is_empty());
        desk.session.close();
    }
    let desk = desk(&folder);
    desk.session.choose_quality(STANDARD).unwrap();
    desk.wait("the new file", is_saved);
    assert!(desk.better.said().iter().any(|said| said == "Three."));
    // The file may be there before the other level speaks: the plan is that of the one in use.
    desk.wait("the other level", |desk| desk.session.quality().using == STANDARD);
    assert_eq!(
        desk.session.saving_plan(id).unwrap().replaces.map(|replaced| replaced.levels),
        Some(vec![BETTER])
    );
}

#[test]
fn a_level_that_something_is_still_to_be_saved_in_stays() {
    let folder = Folder::new("quality-needed");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    let id = desk.session.add_text("One. Two.".to_string(), None).unwrap().id;
    desk.better.think(true);
    desk.session.begin_saving(id).unwrap();
    desk.session.savings().stop(id);
    desk.better.think(false);
    let refused = desk.session.remove_quality(BETTER).unwrap_err();
    assert_eq!(refused.kind, ProblemKind::StillNeeded);
    assert!(has(&folder, "better/voice.bin"));
    assert_eq!(desk.session.quality().using, BETTER, "nothing was changed");
    desk.session.savings().dismiss(id);
    desk.session.remove_quality(BETTER).unwrap();
}

#[test]
fn a_level_is_heard_in_the_voice_that_is_chosen_before_it_is_here() {
    let folder = Folder::new("quality-sample");
    let desk = desk(&folder);
    desk.session.set_voice("bm_lewis").unwrap();
    for id in [BETTER, STANDARD] {
        desk.session.sample_quality(id).unwrap();
        desk.until(id, |event| *event == Event::Sample(Some(id.to_string())));
    }
    assert!(desk.session.sample_quality("../voice").is_err());
}

/// Which file a sample is: that of the level that speaks.
#[test]
fn the_samples_are_those_of_the_level_that_speaks() {
    let folder = Folder::new("quality-samples");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk(&folder);
    let shipped = |name: &str| {
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join("samples");
        std::fs::read(samples.join(name)).unwrap()
    };
    assert!(desk.session.sample_file("af_heart").unwrap() == shipped("af_heart.wav"));
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    assert!(desk.session.sample_file("af_heart").unwrap() == shipped("better-af_heart.wav"));
    assert!(shipped("af_heart.wav") != shipped("better-af_heart.wav"));
}

/// With one more level, of voices of its own: an American woman and a British man.
pub(crate) fn desk_with_others(folder: &Folder, change: impl FnOnce(&mut Vec<Level>)) -> Desk {
    put(folder, "others/voice.bin", b"theirs");
    desk_with(folder, |levels| {
        let mut others = level("others", "other", 0.5);
        others.voices = kokoro::catalogue().skip(3).take(2).collect();
        for voice in &mut others.voices {
            voice.id = format!("o_{}", voice.name.to_lowercase());
        }
        others.assets[0].bytes = 6;
        let engine = Arc::new(Fake::called("other"));
        others.open = Arc::new(move |_| Ok(engine.clone()));
        levels.insert(1, others);
        change(levels);
    })
}

#[test]
fn each_level_has_the_voice_that_was_chosen_in_it_or_one_like_the_last_also_at_the_next_start() {
    let folder = Folder::new("quality-voices");
    let using = |desk: &Desk, id: &'static str| {
        desk.session.choose_quality(id).unwrap();
        desk.wait(id, |desk| desk.session.quality().using == id);
    };
    {
        let desk = desk_with_others(&folder, |_| {});
        desk.session.set_voice("bm_lewis").unwrap();
        let reads = |level: usize| desk.session.quality().levels[level].voice.clone();
        assert_eq!((reads(0), reads(1), reads(2)), ("bm_lewis".into(), "o_george".into(), "bm_lewis".into()));
        using(&desk, "others");
        let voices: Vec<String> = desk.session.voices().into_iter().map(|voice| voice.id).collect();
        assert_eq!(voices, ["o_bella", "o_george"]);
        assert_eq!(desk.session.voice(), "o_george", "a British man, as before");
        assert!(desk.session.set_voice("bm_lewis").is_err());
        desk.session.set_voice("o_bella").unwrap();
        assert_eq!(reads(1), "o_bella", "the window is told who reads");
        using(&desk, STANDARD);
        assert_eq!(desk.session.voice(), "bm_lewis", "it was not forgotten");
        using(&desk, "others");
    }
    let desk = desk_with_others(&folder, |_| {});
    assert_eq!((desk.session.quality().using, desk.session.voice()), ("others", "o_bella".to_string()));
    using(&desk, STANDARD);
    assert_eq!(desk.session.voice(), "bm_lewis");
}

#[test]
fn the_window_is_told_when_another_voice_reads() {
    let folder = Folder::new("quality-who");
    let desk = desk(&folder);
    desk.session.set_voice("bf_emma").unwrap();
    desk.until("the voice", |event| {
        matches!(event, Event::Quality(quality) if quality.levels.iter().all(|level| level.voice == "bf_emma"))
    });
}

#[test]
fn every_voice_of_a_level_can_be_heard_before_it_is_here() {
    let folder = Folder::new("quality-its-voices");
    let desk = desk(&folder);
    desk.session.sample_voice_of(BETTER, "bm_george").unwrap();
    desk.until("the sample", |event| *event == Event::Sample(Some("better/bm_george".to_string())));
    assert!(desk.session.sample_voice_of(BETTER, "../af_heart").is_err());
    assert!(desk.session.sample_voice_of("others", "af_heart").is_err());
}

#[test]
fn the_way_back_leads_to_the_same_voices_if_it_can_and_never_to_what_asks_more() {
    let folder = Folder::new("quality-back-to");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk_with_others(&folder, |_| {});
    let many_waits_with = |id: &'static str, share: f64| {
        desk.session.choose_quality(id).unwrap();
        desk.wait(id, |desk| desk.session.quality().using == id);
        let engine = desk.session.speech_id();
        desk.session.turns().note(&engine, LONG_MS, (LONG_MS as f64 * share) as u64);
        desk.session.quality_here().way_back()
    };
    assert_eq!(
        many_waits_with(BETTER, 1.2),
        Some(STANDARD),
        "others would keep up better, with other voices"
    );
    assert_eq!(many_waits_with("others", 0.9), None, "all else asks more");
}

#[test]
fn a_level_that_needs_a_card_says_what_to_expect_and_is_not_fetched_where_there_is_none() {
    for (cards, expected) in [
        (Ok(Vec::new()), CardFit::No { why: "no-card", needs_mb: 4500, has_mb: None }),
        (a_card(4096), CardFit::No { why: "too-little-memory", needs_mb: 4500, has_mb: Some(4096) }),
        (Err(WhyNot::CannotStart), CardFit::No { why: "cannot-start", needs_mb: 4500, has_mb: None }),
        (Err(WhyNot::OlderSystem), CardFit::No { why: "older-system", needs_mb: 4500, has_mb: None }),
        (a_card(8192), CardFit::Well),
    ] {
        let folder = Folder::new("quality-card");
        let desk = desk_on_a_card(&folder, move || cards.clone());
        let card = |level: usize| desk.session.quality().levels[level].card;
        assert_eq!((card(0), card(1)), (None, Some(CardFit::Looking)));
        desk.session.try_quality();
        desk.wait("a look at the cards", |_| card(1) != Some(CardFit::Looking));
        assert_eq!(card(1), Some(expected));
        desk.wait("the trial", |desk| desk.session.quality().levels[0].keeps_up.is_some());
        assert_eq!(desk.session.quality().levels[1].keeps_up, None, "the processor says nothing of it");
        let chosen = desk.session.choose_quality(BETTER);
        if expected == CardFit::Well {
            chosen.unwrap();
            desk.until_using(BETTER);
            desk.has_spoken(&desk.better, 0.5);
            let measured = desk.session.quality().levels[1].keeps_up;
            assert_eq!(measured.map(|fit| (fit.normal, fit.measured)), Some(("well", true)));
        } else {
            assert!(matches!(chosen.unwrap_err().kind, ProblemKind::NoCard | ProblemKind::CardTrouble));
            assert!(desk.shop.asked.lock().unwrap().is_empty());
        }
    }
}

#[test]
fn a_level_whose_card_is_taken_says_so_when_it_is_chosen_and_the_other_reads_on() {
    let folder = Folder::new("quality-card-busy");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk_on_a_card(&folder, || a_card(8192));
    desk.better.lack(Some(Lacks::CardMemory));
    desk.read("One. Two.");
    desk.until_playing(0, 0);
    desk.better.think(true);
    desk.session.choose_quality(BETTER).unwrap();
    let ready = Some(GettingReady { level: BETTER, first: true });
    desk.wait("it to be told that this takes a while", |desk| desk.session.quality().getting_ready == ready);
    desk.better.think(false);
    desk.until("why not", |event| {
        matches!(event, Event::Quality(told) if matches!(&told.levels[1].state,
            LevelState::Stopped { problem: Some(problem), .. } if problem.kind == ProblemKind::CardBusy))
    });
    let quality = desk.session.quality();
    assert_eq!((quality.using, quality.next, quality.getting_ready), (STANDARD, None, None));
    assert_eq!(quality.stands_in, None, "nothing has changed for whoever listens");
    assert!(has(&folder, "better/voice.bin"), "its file is right");
    assert!(matches!(desk.session.playback(), Playback::Playing(_)));
    // The other program has gone.
    desk.better.lack(None);
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    assert!(desk.shop.asked.lock().unwrap().is_empty());
}

#[test]
fn when_the_card_goes_away_the_standard_one_reads_on_at_that_sentence_and_the_person_is_told() {
    let folder = Folder::new("quality-card-gone");
    put(&folder, "better/voice.bin", FILE);
    {
        let desk = desk_on_a_card(&folder, || a_card(8192));
        desk.session.choose_quality(BETTER).unwrap();
        desk.until_using(BETTER);
        // Half a minute each, so that not all of them are ready beforehand.
        desk.read(&["It was a long way to the sea."; 8].join("\n\n"));
        desk.wait("the first", |desk| matches!(desk.session.playback(), Playback::Playing(_)));
        desk.better.lack(Some(Lacks::Card));
        desk.wait("the end", |desk| {
            desk.forward(1_000);
            desk.session.playback() == Playback::Finished
        });
        let seen = desk.until("the end", |event| matches!(event, Event::Playback(Playback::Finished)));
        assert!(
            !seen.iter().any(|event| matches!(event, Event::Playback(Playback::Failed { .. }))),
            "{seen:?}"
        );
        for sentence in 0..8 {
            let is_heard = |event: &Event| matches!(event, Event::Playback(Playback::Playing(spoken)) if spoken.place.sentence == sentence);
            assert!(seen.iter().any(is_heard), "sentence {sentence} is left out");
        }
        assert!(!desk.standard.said().is_empty());
        let quality = desk.session.quality();
        assert_eq!(quality.using, STANDARD);
        let stands_in = quality.stands_in.expect("it is told");
        assert_eq!((stands_in.level, stands_in.problem.kind), (BETTER, ProblemKind::NoCard));
        // Somebody tries it again too early, and is told so in the same place.
        desk.better.lack(Some(Lacks::CardMemory));
        desk.session.choose_quality(BETTER).unwrap();
        desk.wait("the answer", |desk| {
            let stands_in = desk.session.quality().stands_in;
            stands_in.is_some_and(|stands_in| stands_in.problem.kind == ProblemKind::CardBusy)
        });
        desk.better.lack(None);
        desk.session.choose_quality(BETTER).unwrap();
        desk.until_using(BETTER);
        assert_eq!(desk.session.quality().stands_in, None);
    }
    // It is still the one that was chosen, and is tried at the next start, before anybody waits for it.
    let desk = desk_with_cards(
        &folder,
        |levels| {
            levels[1].needs = Needs::Card { memory_mb: 4500 };
            let open = levels[1].open.clone();
            levels[1].open = Arc::new(move |given: &Given<'_>| {
                let engine = open(given)?;
                (given.news)(News::Unavailable { lacks: Lacks::Program, reason: "made to".to_string() });
                Ok(engine)
            });
        },
        || a_card(8192),
    );
    desk.wait("the other one", |desk| desk.session.quality().stands_in.is_some());
    desk.session.stay_with_quality();
    assert_eq!((desk.session.quality().stands_in, desk.session.quality().using), (None, STANDARD));
}

#[test]
fn while_a_card_does_the_work_it_is_found_out_all_the_same_how_fast_the_processor_is() {
    let folder = Folder::new("quality-card-and-processor");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk_on_a_card(&folder, || a_card(8192));
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    desk.session.try_quality();
    let fit = |level: usize| desk.session.quality().levels[level].keeps_up;
    desk.wait("the trials", |_| fit(0).is_some() && fit(1).is_some());
    assert_eq!((fit(0).map(|fit| fit.measured), fit(1).map(|fit| fit.measured)), (Some(true), Some(true)));
    assert_eq!((desk.session.quality().using, desk.given()), (BETTER, 0), "nothing is heard of it");
}

#[test]
fn whoever_has_a_card_that_is_too_slow_is_offered_the_standard_one() {
    let folder = Folder::new("quality-card-slow");
    put(&folder, "better/voice.bin", FILE);
    let desk = desk_on_a_card(&folder, || a_card(8192));
    desk.session.choose_quality(BETTER).unwrap();
    desk.until_using(BETTER);
    desk.has_spoken(&desk.better, 1.2);
    assert_eq!(desk.session.quality_here().way_back(), Some(STANDARD));
}
