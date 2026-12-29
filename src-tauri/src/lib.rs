//! Read Aloud's window: Tauri around a [`session::Session`].
//!
//! The commands here are the table at the end of `src/backend/types.ts`. They do nothing
//! but pass on: what the app does is in `session`, and below it in `readaloud-core` and
//! `readaloud-player`.

mod check;
mod contract;
mod opened;
mod reading;
mod session;
mod settings;
mod shelf;
#[cfg(test)]
mod testing;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::Speed;
use readaloud_library::DocumentId;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

use check::PageSeen;
use contract::{Document, Entry, Event, Library, Place, Playback, Problem, Reading, Setup, Voice};
use session::{Places, Session};
use shelf::LibraryPlace;

type Held<'a> = State<'a, Arc<Session>>;

/// The first thing the page asks.
#[tauri::command]
fn setup(session: Held<'_>, page: State<'_, Arc<PageSeen>>) -> Setup {
    page.note();
    session.setup()
}

#[tauri::command]
fn start_setup(session: Held<'_>) {
    session.start_setup();
}

#[tauri::command]
fn voices(session: Held<'_>) -> Vec<Voice> {
    session.voices()
}

#[tauri::command]
fn voice(session: Held<'_>) -> String {
    session.voice()
}

#[tauri::command]
fn set_voice(session: Held<'_>, id: String) -> Result<(), Problem> {
    session.set_voice(&id)
}

/// `async`, since it returns when the recording sounds.
#[tauri::command(async)]
fn sample(session: Held<'_>, id: String) -> Result<(), Problem> {
    session.sample(&id)
}

#[tauri::command]
fn stop_sample(session: Held<'_>) {
    session.stop_sample();
}

#[tauri::command]
fn speed(session: Held<'_>) -> Speed {
    session.speed()
}

#[tauri::command]
fn set_speed(session: Held<'_>, speed: f64) -> Result<(), Problem> {
    session.set_speed(speed)
}

// What reads or writes the library is `async`: on a thread of its own and not the window's,
// which would stand still while a slow disk is waited for.

#[tauri::command(async)]
fn library(session: Held<'_>) -> Result<Library, Problem> {
    session.library()
}

#[tauri::command(async)]
fn add_text(session: Held<'_>, text: String, title: Option<String>) -> Result<Entry, Problem> {
    session.add_text(text, title.as_deref())
}

#[tauri::command(async)]
fn add_story(session: Held<'_>) -> Result<Entry, Problem> {
    session.add_story()
}

#[tauri::command(async)]
fn rename(session: Held<'_>, id: DocumentId, title: String) -> Result<(), Problem> {
    session.rename(id, &title)
}

#[tauri::command(async)]
fn remove(session: Held<'_>, id: DocumentId) -> Result<(), Problem> {
    session.remove(id)
}

#[tauri::command(async)]
fn open(session: Held<'_>, id: DocumentId) -> Result<Document, Problem> {
    session.open(id)
}

#[tauri::command(async)]
fn view(session: Held<'_>, id: DocumentId, chapter: Option<usize>) -> Result<Document, Problem> {
    session.view(id, chapter)
}

#[tauri::command]
fn reading(session: Held<'_>) -> Option<Reading> {
    session.reading()
}

#[tauri::command]
fn play(session: Held<'_>, place: Option<Place>) {
    session.play(place);
}

#[tauri::command]
fn pause(session: Held<'_>) {
    session.pause();
}

#[tauri::command]
fn playback(session: Held<'_>) -> Playback {
    session.playback()
}

/// A lock that another thread panicked while holding still holds what it held, and what is
/// kept in the app's locks is valid at every moment: carry on with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// With `checking`, the app tries itself and must leave a person's library alone.
fn places(app: &AppHandle, checking: bool) -> Result<Places, tauri::Error> {
    let paths = app.path();
    let resources = paths.resource_dir()?.join("resources");
    // READALOUD_ONNXRUNTIME is for running from the sources, where nothing is bundled.
    let runtime = match std::env::var_os("READALOUD_ONNXRUNTIME") {
        Some(file) => PathBuf::from(file),
        None => resources.join("onnxruntime").join(OnnxRuntime::library_file_name()),
    };
    Ok(Places {
        voices: paths.app_local_data_dir()?.join("voices"),
        library: if checking {
            LibraryPlace::Memory
        } else {
            LibraryPlace::File(paths.app_local_data_dir()?.join("library.sqlite"))
        },
        runtime,
        samples: resources.join("samples"),
        settings: paths.app_config_dir()?.join("settings.json"),
    })
}

/// `read-aloud --check FILE`: tries the app as it stands here, writes what was found, and
/// closes it with 0 when all of it worked.
fn check_and_close(app: AppHandle, session: Arc<Session>, page: Arc<PageSeen>, report: PathBuf) {
    let finding = check::run(&session, &page);
    let text = finding.lines.join("\n") + "\n";
    eprint!("{text}");
    let written = std::fs::write(&report, text);
    app.exit(if finding.passed && written.is_ok() { 0 } else { 1 });
}

pub fn run() -> Result<(), tauri::Error> {
    let report = check::report_file(std::env::args_os());
    tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();
            let tell = Arc::new(move |event: Event| {
                // Nobody to tell when the window has gone; the app is closing then.
                let _ = match event {
                    Event::Setup(setup) => handle.emit("setup", setup),
                    Event::Library(library) => handle.emit("library", library),
                    Event::Reading(reading) => handle.emit("reading", reading),
                    Event::Playback(playback) => handle.emit("playback", playback),
                    Event::Sample(voice) => handle.emit("sample", voice),
                };
            });
            let session = Session::start(places(app.handle(), report.is_some())?, tell)?;
            let page = Arc::new(PageSeen::default());
            app.manage(session.clone());
            app.manage(page.clone());
            if let Some(report) = report {
                let app = app.handle().clone();
                std::thread::Builder::new()
                    .name("check".to_string())
                    .spawn(move || check_and_close(app, session, page, report))?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            setup,
            start_setup,
            voices,
            voice,
            set_voice,
            sample,
            stop_sample,
            speed,
            set_speed,
            library,
            add_text,
            add_story,
            rename,
            remove,
            open,
            view,
            reading,
            play,
            pause,
            playback
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(session) = app.try_state::<Arc<Session>>()
            {
                session.close();
            }
        });
    Ok(())
}
