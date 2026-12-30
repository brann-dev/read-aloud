//! `read-aloud --check FILE`: the app tries itself, writes what it found to FILE and closes.
//!
//! For the build machines, where nobody looks at the window. It is how an installer is
//! known to give an app that starts, shows its page, gets its voices and speaks, on a
//! system nobody here has. It goes the way a person's first run goes: the same download
//! into the same folder, the same sentence through the same player. Last it says what the program
//! answers that speaks on a graphics card, which counts for nothing here.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use readaloud_voices::cards::{self, Answer};

use crate::contract::{Playback, ProblemKind, Setup};
use crate::session::Session;

const LOOK_EVERY: Duration = Duration::from_millis(100);
const PAGE_PATIENCE: Duration = Duration::from_secs(60);
const VOICES_PATIENCE: Duration = Duration::from_secs(600);
const SPEECH_PATIENCE: Duration = Duration::from_secs(120);
/// A text that lies there untouched for so long after it was asked for is asked for once more.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(1);
const SENTENCE: &str = "The app speaks on this computer.";

/// The file named after `--check` among the program's arguments.
pub fn report_file(arguments: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    let mut arguments = arguments.into_iter().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--check" {
            return arguments.next().map(PathBuf::from);
        }
    }
    None
}

/// Whether the page has asked the app anything yet. Its first question is the proof that
/// the window loaded the page and that the page reaches the app.
#[derive(Debug, Default)]
pub struct PageSeen(AtomicBool);

impl PageSeen {
    pub fn note(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn seen(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// What the check found: a line for each thing tried, and whether all of it worked.
#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub lines: Vec<String>,
    pub passed: bool,
}

/// Tries the page, the voices and a sentence, in that order, and stops at the first that
/// fails. Returns when all is tried, or when a step has taken longer than it ever should.
pub fn run(session: &Arc<Session>, page: &PageSeen) -> Finding {
    let mut lines = Vec::new();
    let passed = tried(&mut lines, "page", page_asks(page))
        && tried(&mut lines, "voices", voices_arrive(session))
        && tried(&mut lines, "speech", sentence_is_spoken(session));
    // Whatever became of the others, and it fails nothing: most build machines have no card, and an app that
    // was built without that program reads all the same. Whoever builds with it looks at this line.
    lines.push(format!("graphics card: {}", program_answers(session)));
    Finding { lines, passed }
}

/// What the program that speaks on a graphics card says when it is started from where the app finds it.
fn program_answers(session: &Session) -> String {
    let begun = Instant::now();
    match cards::ask(session.on_a_card()) {
        Err(why) => format!("its program could not be started: {why}").replace('\n', " "),
        Ok(Answer { version, engine, cards }) => {
            let engine = engine.unwrap_or_else(|| "nothing".to_string());
            let cards = match cards {
                Err(why) => format!("it cannot look for cards: {why}").replace('\n', " "),
                Ok(cards) => {
                    let names: Vec<_> = cards.iter().map(|card| card.name.as_str()).collect();
                    let names =
                        if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
                    format!("{} cards{names}", cards.len())
                }
            };
            let seconds = begun.elapsed().as_secs_f32();
            format!("its program {version} answered with {engine} in it after {seconds:.1} s, {cards}")
        }
    }
}

fn tried(lines: &mut Vec<String>, step: &str, outcome: Result<String, String>) -> bool {
    match outcome {
        Ok(found) => {
            lines.push(format!("{step}: {found}"));
            true
        }
        Err(problem) => {
            lines.push(format!("{step}: FAILED, {problem}"));
            false
        }
    }
}

fn page_asks(page: &PageSeen) -> Result<String, String> {
    let waited = wait(PAGE_PATIENCE, || page.seen().then_some(()))
        .ok_or_else(|| format!("the page asked nothing in {} s", PAGE_PATIENCE.as_secs()))?;
    Ok(format!("it asked for the app's state after {:.1} s", waited.1.as_secs_f32()))
}

fn voices_arrive(session: &Arc<Session>) -> Result<String, String> {
    session.start_setup();
    let (ended, took) = wait(VOICES_PATIENCE, || match session.setup() {
        Setup::Ready => Some(Ok(())),
        Setup::Failed { problem, .. } => Some(Err(format!("{:?}: {}", problem.kind, problem.detail))),
        Setup::Needed { .. } | Setup::Downloading { .. } => None,
    })
    .ok_or_else(|| format!("not ready after {} s: {:?}", VOICES_PATIENCE.as_secs(), session.setup()))?;
    ended?;
    Ok(format!("{} of them ready after {:.1} s", session.voices().len(), took.as_secs_f32()))
}

fn sentence_is_spoken(session: &Arc<Session>) -> Result<String, String> {
    // Into the library in memory that a check is given: a person's own is not touched.
    let entry = session.add_text(SENTENCE.to_string(), None).map_err(|problem| problem.detail)?;
    session.open(entry.id).map_err(|problem| problem.detail)?;
    played_to_its_end(session)
}

/// Asks for the text that is open, and waits until it was read.
///
/// The page acts here too. It opens a text that it hears of before it hears that the text is being read,
/// as it does for a person who has just added one, and a text that is opened is not playing. Where that came
/// after the asking here, nothing was ever said, and the check waited to its end: on one Windows build
/// machine in six (2026-12-30). So a text that lies there untouched is asked for again, and the line says so.
fn played_to_its_end(session: &Session) -> Result<String, String> {
    session.play(None);
    let (mut asked, mut asked_at) = (1, Instant::now());
    let (ended, took) = wait(SPEECH_PATIENCE, || match session.playback() {
        Playback::Finished => Some(Ok(None)),
        // A build machine has none, and the app said so in place of falling over.
        Playback::Failed { problem, .. } if problem.kind == ProblemKind::NoSpeakers => {
            Some(Ok(Some(problem.detail)))
        }
        Playback::Failed { problem, .. } => Some(Err(format!("{:?}: {}", problem.kind, problem.detail))),
        Playback::Idle(_) => {
            if asked_at.elapsed() >= ASK_AGAIN_AFTER {
                session.play(None);
                asked += 1;
                asked_at = Instant::now();
            }
            None
        }
        Playback::Preparing(_) | Playback::Playing(_) | Playback::Paused(_) => None,
    })
    .ok_or_else(|| format!("not finished after {} s: {:?}", SPEECH_PATIENCE.as_secs(), session.playback()))?;
    let again = if asked > 1 {
        format!(", asked for {asked} times: the page had opened the text again")
    } else {
        String::new()
    };
    Ok(match ended? {
        None => format!("a sentence was played to its end in {:.1} s{again}", took.as_secs_f32()),
        Some(detail) => format!("no speakers here, and the app said so ({detail}){again}"),
    })
}

/// Looks until `look` has an answer, and says how long that took. `None` after `patience`.
fn wait<T>(patience: Duration, mut look: impl FnMut() -> Option<T>) -> Option<(T, Duration)> {
    let started = Instant::now();
    loop {
        if let Some(found) = look() {
            return Some((found, started.elapsed()));
        }
        if started.elapsed() >= patience {
            return None;
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, stage};

    fn arguments(given: &[&str]) -> Vec<OsString> {
        given.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_report_file_is_what_follows_the_word() {
        assert_eq!(report_file(arguments(&["read-aloud"])), None);
        assert_eq!(
            report_file(arguments(&["read-aloud", "--check", "found.txt"])),
            Some(PathBuf::from("found.txt"))
        );
        assert_eq!(report_file(arguments(&["read-aloud", "--check"])), None);
        // The program's own name is not an argument, whatever it is.
        assert_eq!(report_file(arguments(&["--check", "found.txt"])), None);
    }

    #[test]
    fn a_sentence_is_spoken_by_way_of_the_library() {
        let folder = Folder::new("check");
        let stage = stage(&folder);
        std::thread::scope(|scope| {
            let check = scope.spawn(|| sentence_is_spoken(&stage.session));
            stage.until_playing(0, 0);
            stage.forward(60_000);
            let found = check.join().unwrap().unwrap();
            assert!(found.contains("played to its end"), "{found}");
        });
    }

    #[test]
    fn a_text_that_the_page_opens_again_is_asked_for_once_more() {
        let folder = Folder::new("check-again");
        let stage = stage(&folder);
        let entry = stage.session.add_text(SENTENCE.to_string(), None).unwrap();
        stage.session.open(entry.id).unwrap();
        std::thread::scope(|scope| {
            let check = scope.spawn(|| played_to_its_end(&stage.session));
            stage.until_playing(0, 0);
            // As the page does when it hears of the text before it hears that it is being read.
            stage.session.open(entry.id).unwrap();
            stage.until_playing(0, 0);
            stage.forward(60_000);
            let found = check.join().unwrap().unwrap();
            assert!(found.contains("played to its end") && found.contains("asked for 2 times"), "{found}");
        });
    }

    #[test]
    fn a_program_that_is_not_there_is_said_so_in_one_line_and_nothing_fails_of_it() {
        let folder = Folder::new("check-card");
        let stage = stage(&folder);
        let found = program_answers(&stage.session);
        assert!(found.starts_with("its program could not be started: ") && !found.contains('\n'), "{found}");
    }

    #[test]
    fn a_step_that_fails_is_marked_and_ends_the_check() {
        let mut lines = Vec::new();
        assert!(tried(&mut lines, "page", Ok("it asked".to_string())));
        assert!(!tried(&mut lines, "voices", Err("offline".to_string())));
        assert_eq!(lines, ["page: it asked", "voices: FAILED, offline"]);
    }

    #[test]
    fn waiting_ends_with_the_answer_or_with_the_patience() {
        let mut looks = 0;
        let found = wait(Duration::from_secs(5), || {
            looks += 1;
            (looks == 2).then_some("there")
        });
        assert_eq!(found.map(|(answer, _)| answer), Some("there"));
        assert_eq!(wait(Duration::ZERO, || None::<()>), None);
    }
}
