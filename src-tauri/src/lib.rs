//! Read Aloud's window: Tauri around a [`session::Session`].
//!
//! The commands here are the table at the end of `src/backend/types.ts`. They do nothing
//! but pass on: what the app does is in `session`, and below it in `readaloud-core` and
//! `readaloud-player`.

mod check;
mod contract;
#[cfg(test)]
mod gaps;
mod intake;
mod memory;
mod opened;
mod phones;
mod quality;
mod reading;
mod savings;
mod session;
mod settings;
mod shelf;
mod show;
#[cfg(test)]
mod testing;
mod updates;
mod upload;

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use readaloud_core::levels::sensible_threads;
use readaloud_core::runtime::OnnxRuntime;
use readaloud_core::speech::{Speed, phonon};
use readaloud_library::{Device, DocumentId};
use readaloud_voices::levels::Parts;
use tauri::ipc::{Invoke, Request};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt as _;

use check::PageSeen;
use contract::{
    Document, Entry, Event, Library, OwnWord, Place, Playback, Problem, Reading, Saving, SavingPlan, Setup,
    SleepChoice, SleepTimer, Tell, Voice,
};
use phones::{PhoneId, Phones, Screen};
use session::{Places, Session};
use shelf::LibraryPlace;
use tauri_plugin_updater::UpdaterExt;
use updates::{Updates, Way};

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

#[tauri::command(async)]
fn own_words(session: Held<'_>) -> Result<Vec<OwnWord>, Problem> {
    session.own_words()
}

#[tauri::command(async)]
fn set_own_word(
    session: Held<'_>,
    word: String,
    said: String,
    before: Option<String>,
) -> Result<(), Problem> {
    session.set_own_word(&word, &said, before.as_deref())
}

#[tauri::command(async)]
fn forget_own_word(session: Held<'_>, word: String) -> Result<(), Problem> {
    session.forget_own_word(&word)
}

/// `async`, since it returns when the word sounds.
#[tauri::command(async)]
fn hear_spelled(session: Held<'_>, said: String) -> Result<(), Problem> {
    session.hear_spelled(&said)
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
fn add_file(session: Held<'_>, request: Request<'_>) -> Result<Entry, Problem> {
    let (name, bytes) = upload::file(request.body(), request.headers())?;
    session.add_file(&name, bytes)
}

#[tauri::command(async)]
fn add_link(session: Held<'_>, url: String) -> Result<Entry, Problem> {
    session.add_link(&url, Device::Computer)
}

#[tauri::command(async)]
fn retry(session: Held<'_>, id: DocumentId) -> Result<Entry, Problem> {
    session.retry(id, Device::Computer)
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

#[tauri::command]
fn sleep_timer(session: Held<'_>) -> SleepTimer {
    session.sleep_timer()
}

#[tauri::command]
fn set_sleep_timer(session: Held<'_>, choice: SleepChoice) -> Result<(), Problem> {
    session.set_sleep_timer(choice)
}

#[tauri::command(async)]
fn phones(phones: State<'_, Arc<Phones>>) -> contract::Phones {
    phones.state()
}

#[tauri::command(async)]
fn set_phones(phones: State<'_, Arc<Phones>>, on: bool) -> Result<(), Problem> {
    phones.turn(on)
}

#[tauri::command(async)]
fn new_phone_code(phones: State<'_, Arc<Phones>>) -> Result<(), Problem> {
    phones.new_code()
}

#[tauri::command(async)]
fn forget_phone(phones: State<'_, Arc<Phones>>, id: PhoneId) -> Result<(), Problem> {
    phones.forget(id)
}

#[tauri::command]
fn savings(session: Held<'_>) -> Vec<Saving> {
    session.savings().list()
}

#[tauri::command(async)]
fn saving_plan(session: Held<'_>, id: DocumentId) -> Result<SavingPlan, Problem> {
    session.saving_plan(id)
}

/// Opens the system's own window for a folder, and says whether one was chosen. The page is not
/// told which: it learns that from the plan, and never names a place on the disk itself.
#[tauri::command]
async fn choose_saving_folder<R: Runtime>(
    window: WebviewWindow<R>,
    session: Held<'_>,
    title: String,
) -> Result<bool, Problem> {
    let (chosen, choice) = tokio::sync::oneshot::channel();
    let window = window.dialog().file().set_parent(&window).set_title(title);
    window.set_directory(session.save_folder()).pick_folder(move |folder| {
        // Nobody waits for it any more when the app is closing.
        let _ = chosen.send(folder);
    });
    match choice.await.map_err(Problem::other)? {
        None => Ok(false),
        Some(folder) => {
            session.set_save_folder(folder.into_path().map_err(Problem::other)?)?;
            Ok(true)
        }
    }
}

#[tauri::command(async)]
fn start_saving(session: Held<'_>, id: DocumentId) -> Result<(), Problem> {
    session.begin_saving(id)
}

#[tauri::command(async)]
fn stop_saving(session: Held<'_>, id: DocumentId) {
    session.savings().stop(id);
}

#[tauri::command(async)]
fn carry_on_saving(session: Held<'_>, id: DocumentId) -> Result<(), Problem> {
    session.savings().carry_on(id)
}

#[tauri::command(async)]
fn dismiss_saving(session: Held<'_>, id: DocumentId) {
    session.savings().dismiss(id);
}

#[tauri::command(async)]
fn show_saved(session: Held<'_>, id: DocumentId) -> Result<(), Problem> {
    let path = session.savings().path(id);
    show::show(&path.ok_or_else(|| Problem::other(format!("document {id} was not saved")))?)
}

#[tauri::command(async)]
fn show_planned(session: Held<'_>, id: DocumentId) -> Result<(), Problem> {
    show::show(&session.planned_path(id)?)
}

#[tauri::command]
fn quality(session: Held<'_>) -> contract::Quality {
    session.quality()
}

#[tauri::command(async)]
fn choose_quality(session: Held<'_>, id: String) -> Result<(), Problem> {
    session.choose_quality(&id)
}

#[tauri::command(async)]
fn stop_quality(session: Held<'_>, id: String) {
    session.stop_quality(&id);
}

#[tauri::command(async)]
fn remove_quality(session: Held<'_>, id: String) -> Result<(), Problem> {
    session.remove_quality(&id)
}

#[tauri::command(async)]
fn sample_quality(session: Held<'_>, id: String) -> Result<(), Problem> {
    session.sample_quality(&id)
}

#[tauri::command(async)]
fn sample_voice_of(session: Held<'_>, id: String, voice: String) -> Result<(), Problem> {
    session.sample_voice_of(&id, &voice)
}

#[tauri::command(async)]
fn try_quality(session: Held<'_>) {
    session.try_quality();
}

#[tauri::command]
fn stay_with_quality(session: Held<'_>) {
    session.stay_with_quality();
}

#[tauri::command(async)]
fn licences(session: Held<'_>) -> Result<String, Problem> {
    session.licences()
}

#[tauri::command]
fn updates(updates: State<'_, Arc<Updates>>) -> contract::Updates {
    updates.state()
}

#[tauri::command]
fn look_for_update(updates: State<'_, Arc<Updates>>) -> Result<(), Problem> {
    updates.look()
}

#[tauri::command]
fn restart_to_update(updates: State<'_, Arc<Updates>>) -> Result<(), Problem> {
    updates.restart()
}

#[tauri::command(async)]
fn open_update_page() -> Result<(), Problem> {
    updates::open_page()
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
        on_a_card: Parts::beside(
            &std::env::current_exe().unwrap_or_default(),
            resources.join("voice-library"),
            Some(paths.app_cache_dir()?.join("graphics")),
        ),
        samples: resources.join("samples"),
        // ONNX Runtime comes with its own, which are as long again.
        licences: ["licences.txt", "onnxruntime/LICENSE.txt", "onnxruntime/ThirdPartyNotices.txt"]
            .map(|file| resources.join(file))
            .to_vec(),
        settings: paths.app_config_dir()?.join("settings.json"),
        waiting: paths.app_cache_dir()?.join("waiting"),
        speech: paths.app_cache_dir()?.join("speech"),
        saving: paths.app_cache_dir()?.join("saving.lock"),
        // Not every Linux has a folder for music.
        music: [paths.audio_dir(), paths.document_dir(), paths.home_dir()].into_iter().flatten().collect(),
    })
}

/// Where a phone finds this computer, and what is kept for it.
fn phone_places(app: &AppHandle) -> Result<phones::Places, tauri::Error> {
    let paths = app.path();
    // For trying it out: with READALOUD_PHONES_LISTEN=127.0.0.1 nobody but this computer is
    // answered. One that is no address must not open the door to the whole house instead.
    let listen = match std::env::var("READALOUD_PHONES_LISTEN") {
        Ok(address) => address.parse().unwrap_or(Ipv4Addr::LOCALHOST),
        Err(_) => Ipv4Addr::UNSPECIFIED,
    };
    Ok(phones::Places {
        remembered: paths.app_config_dir()?.join("phones.json"),
        listen: IpAddr::V4(listen),
        port: phones::PORT,
    })
}

/// A newer version of the app: how this copy gets one, and where it waits.
fn update_parts(app: &AppHandle, way: Way, tell: Tell) -> Result<updates::Parts, tauri::Error> {
    let paths = app.path();
    let (asking, restarting) = (app.clone(), app.clone());
    Ok(updates::Parts {
        way,
        version: app.package_info().version.to_string(),
        looked: paths.app_config_dir()?.join("update.json"),
        waiting: paths.app_cache_dir()?.join("update"),
        updater: Box::new(move || {
            let app = asking.clone();
            // On Windows the plugin starts the installer and ends the program, past `RunEvent::Exit`.
            let closing = move || {
                close_down(&app);
                app.cleanup_before_exit();
            };
            updates::asking(asking.updater_builder()).on_before_exit(closing).build()
        }),
        restart: Box::new(move || restarting.request_restart()),
        tell,
    })
}

/// What has to be done before the program ends, however it does.
fn close_down(app: &AppHandle) {
    if let Some(phones) = app.try_state::<Arc<Phones>>() {
        phones.close();
    }
    if let Some(session) = app.try_state::<Arc<Session>>() {
        session.close();
    }
}

/// The screens as they are inside the program, for a phone to be shown too.
fn screens(app: &AppHandle) -> phones::Screens {
    let assets = app.asset_resolver();
    Box::new(move |name| {
        let asset = assets.get(name.to_string())?;
        Some(Screen { bytes: asset.bytes, kind: asset.mime_type })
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

/// The table at the end of `src/backend/types.ts`.
fn commands<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        setup,
        start_setup,
        voices,
        voice,
        set_voice,
        sample,
        stop_sample,
        speed,
        set_speed,
        own_words,
        set_own_word,
        forget_own_word,
        hear_spelled,
        library,
        add_text,
        add_story,
        add_file,
        add_link,
        retry,
        rename,
        remove,
        open,
        view,
        reading,
        play,
        pause,
        playback,
        sleep_timer,
        set_sleep_timer,
        phones,
        set_phones,
        new_phone_code,
        forget_phone,
        savings,
        saving_plan,
        choose_saving_folder,
        start_saving,
        stop_saving,
        carry_on_saving,
        dismiss_saving,
        show_saved,
        show_planned,
        updates,
        look_for_update,
        restart_to_update,
        open_update_page,
        quality,
        choose_quality,
        stop_quality,
        remove_quality,
        sample_quality,
        sample_voice_of,
        try_quality,
        stay_with_quality,
        licences
    ]
}

pub fn run() -> Result<(), tauri::Error> {
    // First of all, while there is no other thread.
    phonon::use_threads(sensible_threads());
    let report = check::report_file(std::env::args_os());
    tauri::Builder::default()
        // Only this side opens its windows. The page is not let to: src-tauri/capabilities has no
        // word of it.
        .plugin(tauri_plugin_dialog::init())
        // The page is given none of its commands (`capabilities/`): `updates` asks it from here.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let listening = Arc::new(OnceLock::<Arc<Phones>>::new());
            let phones = listening.clone();
            let tell = Arc::new(move |event: Event| {
                if let Some(phones) = phones.get() {
                    phones.hear(&event);
                }
                // Nobody to tell when the window has gone; the app is closing then.
                let _ = match event {
                    Event::Setup(setup) => handle.emit("setup", setup),
                    Event::Library(library) => handle.emit("library", library),
                    Event::Reading(reading) => handle.emit("reading", reading),
                    Event::Playback(playback) => handle.emit("playback", playback),
                    Event::Sample(voice) => handle.emit("sample", voice),
                    Event::SleepTimer(timer) => handle.emit("sleep-timer", timer),
                    Event::Phones(phones) => handle.emit("phones", phones),
                    Event::Savings(savings) => handle.emit("savings", savings),
                    Event::Updates(updates) => handle.emit("updates", updates),
                    Event::Quality(quality) => handle.emit("quality", quality),
                    Event::OwnWords(words) => handle.emit("own-words", words),
                    Event::Heard(_) => Ok(()),
                };
            });
            let session = Session::start(places(app.handle(), report.is_some())?, tell.clone())?;
            // The check is of the version it was started from, and asks for no other.
            let way = if report.is_some() { Way::Off } else { Way::of_this_copy(&app.env()) };
            let updates = Updates::start(update_parts(app.handle(), way, tell.clone())?);
            app.manage(updates.clone());
            std::thread::Builder::new().name("updates".to_string()).spawn(move || {
                std::thread::sleep(updates::AFTER_START);
                updates.look_if_due();
            })?;
            // The app's check of itself lets nobody in: what phones may do is not its business.
            if report.is_none() {
                let (screens, places) = (screens(app.handle()), phone_places(app.handle())?);
                let phones = Arc::new(Phones::start(session.clone(), screens, tell, places)?);
                app.manage(phones.clone());
                // Only now, so that nothing they are told comes before there are any.
                let _ = listening.set(phones);
            }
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
        .invoke_handler(commands())
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                close_down(app);
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, stage};
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
    use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};
    use tauri::webview::InvokeRequest;

    #[test]
    fn every_command_the_window_calls_is_there() {
        let contract = include_str!("../../src/backend/types.ts");
        let here = include_str!("lib.rs");
        let list = here.split_once("generate_handler![").unwrap().1.split_once(']').unwrap().0;
        let mut there: Vec<&str> = list.split(',').map(str::trim).collect();
        // " * | addFile | `add_file` | ... |"
        let mut called: Vec<&str> = (contract.lines())
            .filter_map(|line| line.strip_prefix(" * | ")?.split('|').nth(1)?.trim().strip_prefix('`'))
            .filter_map(|command| command.strip_suffix('`'))
            .collect();
        there.sort_unstable();
        called.sort_unstable();
        assert_eq!(called, there);
    }

    /// An app looks for a version newer than Cargo's; the release and the phones' page have npm's.
    #[test]
    fn the_app_has_one_version() {
        let npm: Value = serde_json::from_str(include_str!("../../package.json")).unwrap();
        assert_eq!(npm["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn the_page_itself_may_only_hear_events() {
        // Above all it may not open the system's windows, which the plugin for them would do.
        let capability: Value = serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        assert_eq!(capability["permissions"], json!(["core:event:default"]));
    }

    #[test]
    fn a_file_comes_through_the_call_as_its_bytes_and_the_name_in_a_header() {
        let folder = Folder::new("call");
        let stage = stage(&folder);
        let app = mock_builder()
            .manage(stage.session.clone())
            .invoke_handler(commands())
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
        let call = |cmd: &str, body: InvokeBody, headers: &[(&'static str, &'static str)]| {
            let headers =
                headers.iter().map(|&(name, value)| (name.parse().unwrap(), value.parse().unwrap()));
            let request = InvokeRequest {
                cmd: cmd.to_string(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                // The address the app's own page has: any other is a stranger's, and is
                // refused every command.
                url: if cfg!(any(windows, target_os = "android")) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body,
                headers: headers.collect(),
                invoke_key: INVOKE_KEY.to_string(),
            };
            get_ipc_response(&window, request).map(|answer| match answer {
                InvokeResponseBody::Json(text) => serde_json::from_str::<Value>(&text).unwrap(),
                InvokeResponseBody::Raw(bytes) => panic!("{} bytes", bytes.len()),
            })
        };

        let bytes = || b"Dear Ruth.".to_vec();
        let name = [("name", "Caf%C3%A9.txt")];
        let entry = call("add_file", InvokeBody::Raw(bytes()), &name).unwrap();
        assert_eq!((&entry["title"], &entry["state"]), (&json!("Caf\u{e9}"), &json!("reading")));
        let refused = call("add_file", InvokeBody::Json(json!(bytes())), &name).unwrap_err();
        assert_eq!(refused["kind"], "other");
        let refused = call("add_link", InvokeBody::Json(json!({"url": ""})), &[]).unwrap_err();
        assert_eq!(refused["kind"], "page-unreachable");
        let refused = call("retry", InvokeBody::Json(json!({"id": 99})), &[]).unwrap_err();
        assert_eq!(refused["kind"], "other");
    }
}
