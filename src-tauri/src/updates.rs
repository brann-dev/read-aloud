//! A newer version of the app itself: looked for once a day at most, fetched quietly, and put
//! in the place of this one when the person says so.
//!
//! The work is that of Tauri's own plugin. It asks one address, takes a file only when it was
//! signed with this app's key and for the version that was announced, and exchanges the app for
//! it. What is here: when to look, what is told, and that a file that was fetched is still
//! there after the app was closed. `docs/privacy.md` says what is sent, and a test holds this
//! to it.

mod page;
#[cfg(test)]
mod tests;

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::Env;
use tauri::async_runtime::block_on;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri_plugin_updater::{Error, Update, Updater, UpdaterBuilder};

use crate::contract::{self, Event, Newer, Problem, ProblemKind, Tell};
use crate::lock;
use crate::settings::{read_json, save_json};
pub use page::open_page;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Until the first look after a start: the window and the voices come first.
pub const AFTER_START: Duration = Duration::from_secs(5);
/// For the whole of the small file that says which version is the newest.
const LOOK_PATIENCE: Duration = Duration::from_secs(30);
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
/// How long a download may stand still. It may take as long as it likes.
const READ_PATIENCE: Duration = Duration::from_secs(60);
/// The window hears of the download's progress this often at most.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
/// What this app calls itself to the server. The plugin would give its own name and version.
const NAME: &str = "read-aloud";

/// How this copy of the app gets a newer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// It replaces itself.
    Itself,
    /// The person installs it. A Debian package belongs to the system: the plugin would ask for
    /// the administrator's password and run `dpkg` with it, which is not this app's to do.
    Person,
    /// It was not installed: it runs from the sources, or out of a folder it was built in.
    /// The plugin does not notice, and would write over whatever it was started from.
    Off,
}

impl Way {
    pub fn of_this_copy(env: &Env) -> Self {
        Self::of(bundle_type(), env)
    }

    #[cfg(target_os = "linux")]
    fn of(bundle: Option<BundleType>, env: &Env) -> Self {
        match bundle {
            // Not one that somebody has unpacked: there is no file then to put another in place of.
            Some(BundleType::AppImage) if env.appimage.is_some() => Self::Itself,
            Some(BundleType::Deb) => Self::Person,
            _ => Self::Off,
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn of(bundle: Option<BundleType>, _env: &Env) -> Self {
        match bundle {
            Some(BundleType::Nsis) => Self::Itself,
            // Said of every program on a Mac, also of one that is in no application.
            Some(BundleType::App) if tauri::utils::platform::current_exe().is_ok_and(is_in_application) => {
                Self::Itself
            }
            _ => Self::Off,
        }
    }
}

/// `Read Aloud.app/Contents/MacOS/read-aloud`
#[cfg(any(test, not(target_os = "linux")))]
fn is_in_application(program: PathBuf) -> bool {
    let mut around = program.ancestors().skip(1);
    around.next().is_some_and(|folder| folder.ends_with("Contents/MacOS"))
        && around.nth(1).is_some_and(|folder| folder.extension().is_some_and(|ending| ending == "app"))
}

pub struct Parts {
    pub way: Way,
    /// The version that runs.
    pub version: String,
    /// The small file that says when somebody last looked.
    pub looked: PathBuf,
    /// The folder where a newer version waits until it is put in place.
    pub waiting: PathBuf,
    /// The plugin, as [`asking`] sets it up.
    pub updater: Box<dyn Fn() -> Result<Updater, Error> + Send + Sync>,
    /// Closes the app and starts it again.
    pub restart: Box<dyn Fn() + Send + Sync>,
    pub tell: Tell,
}

pub struct Updates {
    parts: Parts,
    newer: Mutex<Newer>,
    /// Somebody is looking, or fetching.
    busy: AtomicBool,
    /// Held while the files in the waiting folder are read or changed.
    files: Mutex<()>,
}

/// What is kept of the last look.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Looked {
    /// Milliseconds since 1970.
    looked_at: Option<i64>,
    /// The version that looked and found nothing newer.
    newest: Option<String>,
}

/// How the app asks: it says what kind of program it is and nothing else, and does not wait
/// for ever.
pub fn asking(builder: UpdaterBuilder) -> UpdaterBuilder {
    builder.timeout(LOOK_PATIENCE).configure_client(|client| {
        client
            .user_agent(NAME)
            // GitHub answers with other addresses. Those need not hear where one comes from.
            .referer(false)
            .connect_timeout(CONNECT_PATIENCE)
            .read_timeout(READ_PATIENCE)
    })
}

impl Updates {
    /// Asks nobody. What an earlier start has found is there again.
    pub fn start(parts: Parts) -> Arc<Self> {
        let updates = Self {
            parts,
            newer: Mutex::new(Newer::Off),
            busy: AtomicBool::new(false),
            files: Mutex::new(()),
        };
        if updates.parts.way != Way::Off {
            *lock(&updates.newer) = updates.found_earlier();
        }
        Arc::new(updates)
    }

    pub fn state(&self) -> contract::Updates {
        self.with(lock(&self.newer).clone())
    }

    /// Looks for a newer version, if nobody has for a day.
    pub fn look_if_due(self: &Arc<Self>) {
        let looked: Looked = read_json(&self.parts.looked);
        if self.parts.way != Way::Off && is_due(looked.looked_at, now_ms()) {
            // Without a thread to spare there is another day.
            let _ = self.look();
        }
    }

    /// Looks for a newer version and fetches it, on a thread of its own. What comes of it is
    /// told. Does nothing while that is going on already.
    pub fn look(self: &Arc<Self>) -> Result<(), Problem> {
        if self.parts.way == Way::Off {
            return Err(Problem::other("this copy of the app was not installed"));
        }
        if self.busy.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let (updates, busy) = (self.clone(), Busy(self.clone()));
        let thread = std::thread::Builder::new().name("updates".to_string());
        thread.spawn(move || updates.look_now(busy)).map(drop).map_err(Problem::other)
    }

    /// Puts the newer version that is ready in the place of this one, and starts it.
    pub fn restart(self: &Arc<Self>) -> Result<(), Problem> {
        let version = {
            let mut newer = lock(&self.newer);
            let Newer::Ready { version } = &*newer else {
                return Err(Problem::other("there is no newer version to start"));
            };
            let version = version.clone();
            *newer = Newer::Restarting { version: version.clone() };
            (self.parts.tell)(Event::Updates(self.with(newer.clone())));
            version
        };
        let updates = self.clone();
        let ready = Newer::Ready { version: version.clone() };
        let thread = std::thread::Builder::new().name("new version".to_string());
        let started = thread.spawn(move || match updates.put_in_place() {
            Ok(()) => (updates.parts.restart)(),
            Err(problem) => updates.not_put_in_place(version, problem),
        });
        started.map(drop).map_err(|error| {
            self.say(ready);
            Problem::other(error)
        })
    }

    fn with(&self, newer: Newer) -> contract::Updates {
        contract::Updates { version: self.parts.version.clone(), newer }
    }

    fn say(&self, now: Newer) {
        self.say_if(|_| true, now, None);
    }

    /// Locked while it tells, so that the window never hears of an older state after a newer.
    /// With the last word of a look comes `busy`: whoever hears it may ask for another at once.
    fn say_if(&self, right: impl Fn(&Newer) -> bool, now: Newer, busy: Option<Busy>) {
        let mut newer = lock(&self.newer);
        drop(busy);
        if right(&newer) && *newer != now {
            *newer = now;
            (self.parts.tell)(Event::Updates(self.with(newer.clone())));
        }
    }

    fn found_earlier(&self) -> Newer {
        let _files = lock(&self.files);
        if let Some(update) = self.kept() {
            let version = update.version;
            match self.parts.way {
                Way::Person => return Newer::ByHand { version, problem: None },
                _ if self.package().exists() => return Newer::Ready { version },
                _ => {}
            }
        }
        let mut looked: Looked = read_json(&self.parts.looked);
        // What was found is this very version by now, unless it was never fetched whole.
        if self.announced().is_some_and(|announced| announced.is_none()) {
            looked.newest = Some(self.parts.version.clone());
            // If it cannot be written down, Settings say nothing until the next look.
            let _ = save_json(&self.parts.looked, &looked);
        }
        self.clear();
        if looked.newest.as_ref() == Some(&self.parts.version) { Newer::Newest } else { Newer::Unknown }
    }

    fn look_now(&self, busy: Busy) {
        // A version that is there stays so while another is looked for, and when that fails.
        let nothing_there = |newer: &Newer| {
            !matches!(newer, Newer::Ready { .. } | Newer::ByHand { .. } | Newer::Restarting { .. })
        };
        let tell = |now: Newer| self.say_if(nothing_there, now, None);
        tell(Newer::Looking);
        let found = self.find(&tell);
        // Where nobody was reached, nobody was asked.
        let counts =
            !matches!(&found, Err(Problem { kind: ProblemKind::Offline | ProblemKind::Interrupted, .. }));
        if counts {
            let newest = matches!(found, Ok(Newer::Newest)).then(|| self.parts.version.clone());
            // If it cannot be written down, the next start looks again.
            let _ = save_json(&self.parts.looked, &Looked { looked_at: Some(now_ms()), newest });
        }
        match found {
            // Once the person has pressed the button, what was ready is on its way.
            Ok(now) => self.say_if(|newer| !matches!(newer, Newer::Restarting { .. }), now, Some(busy)),
            Err(problem) => self.say_if(nothing_there, Newer::Failed { problem }, Some(busy)),
        }
    }

    fn find(&self, tell: &dyn Fn(Newer)) -> Result<Newer, Problem> {
        let updater = (self.parts.updater)().map_err(|error| problem(&error))?;
        let Some(update) = block_on(updater.check()).map_err(|error| problem(&error))? else {
            // One that was found earlier has been withdrawn.
            let _files = lock(&self.files);
            self.clear();
            return Ok(Newer::Newest);
        };
        let version = update.version.clone();
        if self.parts.way == Way::Person {
            let _files = lock(&self.files);
            self.keep(&update, None).map_err(file_problem)?;
            return Ok(Newer::ByHand { version, problem: None });
        }
        let is_here = {
            let _files = lock(&self.files);
            self.package().exists() && self.kept().is_some_and(|kept| kept.version == version)
        };
        if !is_here {
            let bytes = self.fetch(&update, tell)?;
            let _files = lock(&self.files);
            self.keep(&update, Some(&bytes)).map_err(file_problem)?;
        }
        Ok(Newer::Ready { version })
    }

    /// The file is only returned when its signature is right.
    fn fetch(&self, update: &Update, tell: &dyn Fn(Newer)) -> Result<Vec<u8>, Problem> {
        let progress = |done_bytes, total_bytes| {
            tell(Newer::Fetching { version: update.version.clone(), done_bytes, total_bytes });
        };
        progress(0, None);
        let (mut done, mut told) = (0, Instant::now());
        let download = update.download(
            |bytes, total| {
                done += u64::try_from(bytes).unwrap_or(0);
                if told.elapsed() >= PROGRESS_EVERY {
                    told = Instant::now();
                    progress(done, total);
                }
            },
            || (),
        );
        block_on(download).map_err(|error| problem(&error))
    }

    fn put_in_place(&self) -> Result<(), Problem> {
        let (update, bytes) = {
            let _files = lock(&self.files);
            let update = self.kept().ok_or_else(|| Problem::other("the newer version is gone"))?;
            (update, std::fs::read(self.package()).map_err(file_problem)?)
        };
        // Looks at the signature once more. On Windows it does not return: the installer is
        // started, and the app closes.
        update.install(bytes).map_err(|error| problem(&error))
    }

    fn not_put_in_place(&self, version: String, problem: Problem) {
        if problem.kind == ProblemKind::Damaged {
            let _files = lock(&self.files);
            self.clear();
            return self.say(Newer::Failed { problem });
        }
        self.say(Newer::ByHand { version, problem: Some(problem) });
    }

    fn package(&self) -> PathBuf {
        self.parts.waiting.join("package")
    }

    /// The answer in which the version was announced, as it came.
    fn announcement(&self) -> PathBuf {
        self.parts.waiting.join("announced.json")
    }

    /// Written last, and read first: with it the rest is there.
    fn keep(&self, update: &Update, package: Option<&[u8]>) -> io::Result<()> {
        self.clear();
        std::fs::create_dir_all(&self.parts.waiting)?;
        if let Some(package) = package {
            std::fs::write(self.package(), package).inspect_err(|_| self.clear())?;
        }
        std::fs::write(self.announcement(), update.raw_json.to_string()).inspect_err(|_| self.clear())
    }

    /// A version that was found, and is newer than this one.
    fn kept(&self) -> Option<Update> {
        self.announced().flatten()
    }

    /// The version that was found last, if anything of it is kept: `Some(None)` when it is no
    /// newer than this one.
    fn announced(&self) -> Option<Option<Update>> {
        let announced = std::fs::read(self.announcement()).ok()?;
        let announced = serde_json::from_slice(&announced).ok()?;
        (self.parts.updater)().ok()?.restore_update(announced).ok()
    }

    fn clear(&self) {
        // The announcement first: without it nothing else counts. What cannot be removed is
        // written over by the next one.
        let _ = std::fs::remove_file(self.announcement());
        let _ = std::fs::remove_dir_all(&self.parts.waiting);
    }
}

/// Another look may begin when this is dropped, however the last one ended.
struct Busy(Arc<Updates>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::SeqCst);
    }
}

/// Also when the clock says that the last look is still to come: one of the two was wrong.
fn is_due(looked_at: Option<i64>, now: i64) -> bool {
    looked_at.is_none_or(|looked_at| !(0..DAY_MS).contains(&(now - looked_at)))
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

fn file_problem(error: io::Error) -> Problem {
    let kind =
        if error.kind() == io::ErrorKind::StorageFull { ProblemKind::NoSpace } else { ProblemKind::Other };
    Problem { kind, detail: error.to_string() }
}

/// `Offline` and `Interrupted` are said only where trying again soon may help.
fn problem(error: &Error) -> Problem {
    let kind = match error {
        Error::Reqwest(error) if error.is_connect() => ProblemKind::Offline,
        // What is there is not the file that says which version is the newest.
        Error::Reqwest(error) if error.is_decode() && !error.is_timeout() => ProblemKind::Other,
        Error::Reqwest(_) => ProblemKind::Interrupted,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion
        | Error::InvalidUpdaterFormat
        | Error::BinaryNotFoundInArchive => ProblemKind::Damaged,
        Error::Io(error) if error.kind() == io::ErrorKind::StorageFull => ProblemKind::NoSpace,
        _ => ProblemKind::Other,
    };
    Problem { kind, detail: error.to_string() }
}
