//! Read Aloud's window: Tauri around a [`session::Session`].
//!
//! The commands here are the table at the end of `src/backend/types.ts`. They do nothing
//! but pass on: what the app does is in `session`, and below it in `readaloud-core` and
//! `readaloud-player`.

mod check;
mod contract;
mod session;
mod settings;

use std::path::PathBuf;
use std::sync::Arc;

use readaloud_core::runtime::OnnxRuntime;
use tauri::{AppHandle, Emitter, Manager, State};

use check::PageSeen;
use contract::{Document, Playback, Problem, Setup, Voice};
use session::{Event, Places, Session};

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

/// On a thread of its own, not the window's: a whole book takes a moment to cut into sentences.
#[tauri::command(async)]
fn open(session: Held<'_>, text: String) -> Document {
    session.open(text)
}

#[tauri::command]
fn play(session: Held<'_>, sentence: Option<usize>) {
    session.play(sentence);
}

#[tauri::command]
fn pause(session: Held<'_>) {
    session.pause();
}

#[tauri::command]
fn playback(session: Held<'_>) -> Playback {
    session.playback()
}

fn places(app: &AppHandle) -> Result<Places, tauri::Error> {
    let paths = app.path();
    // READALOUD_ONNXRUNTIME is for running from the sources, where nothing is bundled.
    let runtime = match std::env::var_os("READALOUD_ONNXRUNTIME") {
        Some(file) => PathBuf::from(file),
        None => {
            paths.resource_dir()?.join("resources").join("onnxruntime").join(OnnxRuntime::library_file_name())
        }
    };
    Ok(Places {
        voices: paths.app_local_data_dir()?.join("voices"),
        runtime,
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
                    Event::Playback(playback) => handle.emit("playback", playback),
                };
            });
            let session = Session::start(places(app.handle())?, tell);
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
            open,
            play,
            pause,
            playback
        ])
        .run(tauri::generate_context!())
}
