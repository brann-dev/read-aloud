//! With the real plugin, against a server on this computer that says what each test needs. The
//! files were signed with a key made for these tests, whose private half is gone.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri_plugin_updater::UpdaterExt;

use super::*;
use crate::contract::{Event, ProblemKind};
use crate::settings::read_json;
use crate::testing::Folder;

const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDJGNzlCNUFENURDMThEMzQKUldRMGpjRmRyYlY1TDBEY01yemhKcmJqNlBibWJIZ0QvSWwwTXpWWWdMVldhdy9mSnNjWC9reWoK";
/// Of [`package`] with 'n' in it, signed for version 9.9.9.
const NEWER: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRMGpjRmRyYlY1TDExek1vNjRmSnE1T2xVN29ldVhxc2Z1RFVraVV1THZRTlVuNGIzNmtJZ0QzSzNSSTFUdVZmZmRqT2xkVzZPQlFqV3ROZVBMMFhVcWNoUm85cWZISXd3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NTkzNDcwCWZpbGU6bmV3ZXIJdmVyc2lvbjo5LjkuOQo1RUJ2WjRzZGpCWGkvTzV6b0dhRXZJN0ZVMmMwM0JCeHVyVFV4QjNPVll1a3NXUDB4OFVQRFlBdndLQ2NUeXFqOUE5aGdtL0g0Z0h0ZjJXZkVwWjFCZz09Cg==";
/// Of [`package`] with 'o' in it, signed for version 0.0.1.
const OLDER: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRMGpjRmRyYlY1TDhXaXpNNVhLSlJ4dUFWc08zT1QzS3hsRmZRVTFwdTdkVzZpOWRrVVZiZjRJa2x3VTBEY0VkZEVEL3M4aEs0a0lRYkM3SjVyS2dqZUI2VWpYL3ZSTFFJPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NTkzNDcwCWZpbGU6b2xkZXIJdmVyc2lvbjowLjAuMQpIK0cwT2RwOTNockZhczFhVVNTUnFxZ2RXRlpwTzVpSlRlck4vdUh0a0c3eXZEQ2RGTG1PZUo2WlFaVXJ6S2g1eHM5NkV0Tnc0eWNDaGN2MTFiSEFBUT09Cg==";
/// Of the same file as [`NEWER`], for the same version, with somebody else's key.
const STRANGERS: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRZHQ1T0trYXJFMzFwV2t2OGxEenYvRUVUbGxrbkxERjlJeDBVTDFUNk5leGcyemg3eTM0cEhTVXJMZFhid1c4RmkrdXZjL2txZmFHVDNpdk9RYVpyZkJ6bUVYaEQ2a1FJPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NTkzNDcwCWZpbGU6c3RyYW5nZXJzCXZlcnNpb246OS45LjkKUG9jWHFTdHBWZWR1T2REZ3d6NjQ0VVhGQ3BnNkwwdlJUdWdCMGFLQTcxWTF5SEwvd3NxTENlU3ozZ2ppS0VvckkwZVI3Y1VVb3E1N1RqWk5WQkF1RGc9PQo=";

const PATIENCE: Duration = Duration::from_secs(20);

/// What is served: enough of a program for the plugin to take it for an AppImage.
fn package(filling: u8) -> Vec<u8> {
    [b"\x7fELF".as_slice(), &[filling; 60]].concat()
}

/// What a request was: its first line, and its headers in small letters and in order.
type Asked = Vec<String>;

/// A server for one test. It answers with the file of the name that is asked for, says that there
/// is none, or sends on to another as GitHub does: that is a file with "to: NAME" in it.
struct Shop {
    address: String,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Shop {
    fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let files = Arc::new(Mutex::new(HashMap::<String, Vec<u8>>::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let shop = Self { address, files: files.clone(), asked: asked.clone() };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let mut lines: Asked =
                    lines.map(Result::unwrap).take_while(|line| !line.is_empty()).collect();
                lines[1..].sort_unstable_by_key(|line| line.to_lowercase());
                let name = lines[0].split(' ').nth(1).unwrap().trim_start_matches('/').to_string();
                asked.lock().unwrap().push(lines);
                let file = files.lock().unwrap().get(&name).cloned();
                let (status, body) = match file {
                    Some(bytes) => match bytes.strip_prefix(b"to: ") {
                        None => ("200 OK".to_string(), bytes),
                        Some(name) => {
                            let name = String::from_utf8_lossy(name);
                            (format!("302 Found\r\nLocation: /{name}"), Vec::new())
                        }
                    },
                    None => ("404 Not Found".to_string(), b"Not Found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&[head.as_bytes(), &body].concat());
            }
        });
        shop
    }

    fn put(&self, name: &str, bytes: Vec<u8>) {
        self.files.lock().unwrap().insert(name.to_string(), bytes);
    }

    /// Says that there is a version, and that it is this file.
    fn announce(&self, version: &str, bytes: Vec<u8>, signature: &str) {
        self.put("app", bytes);
        let file = json!({"url": format!("{}/app", self.address), "signature": signature});
        let systems = ["linux-x86_64", "linux-aarch64", "darwin-aarch64", "windows-x86_64"];
        let platforms: serde_json::Map<_, _> =
            systems.iter().map(|system| (system.to_string(), file.clone())).collect();
        self.put("latest.json", json!({"version": version, "platforms": platforms}).to_string().into());
    }

    /// The names that were asked for since the last time.
    fn asked_for(&self) -> Vec<String> {
        let asked = std::mem::take(&mut *self.asked.lock().unwrap());
        asked.iter().map(|lines| lines[0].split(' ').nth(1).unwrap().to_string()).collect()
    }
}

type Hearing = Box<dyn FnOnce() + Send>;

/// The app, installed in the test's folder. It is version 0.1.0 unless a test says otherwise.
struct Installed {
    updates: Arc<Updates>,
    events: Receiver<Event>,
    restarted: Arc<AtomicUsize>,
    /// Called once, by whoever tells of the first failure and while they do.
    hearing: Arc<Mutex<Option<Hearing>>>,
    _app: tauri::App<MockRuntime>,
}

fn installed(folder: &Folder, shop: &Shop, way: Way) -> Installed {
    installed_as("0.1.0", folder, shop, way)
}

fn installed_as(version: &str, folder: &Folder, shop: &Shop, way: Way) -> Installed {
    let program = folder.path().join("Read Aloud.AppImage");
    if !program.exists() {
        std::fs::write(&program, "the old one").unwrap();
    }
    let mut context = mock_context(noop_assets());
    let settings = json!({
        "pubkey": KEY,
        "endpoints": [format!("{}/latest.json", shop.address)],
        "requireSignedVersion": true,
        "dangerousInsecureTransportProtocol": true
    });
    context.config_mut().plugins.0.insert("updater".to_string(), settings);
    context.package_info_mut().version = version.parse().unwrap();
    let app = mock_builder().plugin(tauri_plugin_updater::Builder::new().build()).build(context).unwrap();
    let handle = app.handle().clone();
    let (tell, events) = channel();
    let tell = Mutex::new(tell);
    let hearing = Arc::new(Mutex::new(None::<Hearing>));
    let heard = hearing.clone();
    let restarted = Arc::new(AtomicUsize::new(0));
    let restarts = restarted.clone();
    let updates = Updates::start(Parts {
        way,
        version: version.to_string(),
        looked: folder.path().join("update.json"),
        waiting: folder.path().join("update"),
        updater: Box::new(move || asking(handle.updater_builder()).executable_path(&program).build()),
        restart: Box::new(move || {
            restarts.fetch_add(1, Ordering::SeqCst);
        }),
        tell: Arc::new(move |event| {
            let failed =
                matches!(&event, Event::Updates(updates) if matches!(updates.newer, Newer::Failed { .. }));
            drop(tell.lock().unwrap().send(event));
            if let Some(hearing) = heard.lock().unwrap().take_if(|_| failed) {
                hearing();
            }
        }),
    });
    Installed { updates, events, restarted, hearing, _app: app }
}

impl Installed {
    fn newer(&self) -> Newer {
        self.updates.state().newer
    }

    /// Everything that is told until it is this.
    fn until(&self, what: &str, wanted: impl Fn(&Newer) -> bool) -> Vec<Newer> {
        let mut seen = Vec::new();
        loop {
            match self.events.recv_timeout(PATIENCE) {
                Ok(Event::Updates(updates)) => {
                    seen.push(updates.newer);
                    if wanted(seen.last().unwrap()) {
                        return seen;
                    }
                }
                Ok(other) => panic!("told of {other:?}"),
                Err(_) => panic!("waited for {what} and saw only {seen:?}"),
            }
        }
    }

    fn until_ready(&self) -> Vec<Newer> {
        self.until("a newer version", |newer| matches!(newer, Newer::Ready { .. }))
    }

    fn until_failed(&self) -> Problem {
        let seen = self.until("a failure", |newer| matches!(newer, Newer::Failed { .. }));
        match seen.last() {
            Some(Newer::Failed { problem }) => problem.clone(),
            other => panic!("{other:?}"),
        }
    }
}

fn looked_at(folder: &Folder) -> Option<i64> {
    read_json::<Value>(&folder.path().join("update.json"))["lookedAt"].as_i64()
}

fn wait(what: &str, there: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !there() {
        assert!(Instant::now() < deadline, "waited for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn forget_the_day(folder: &Folder) {
    std::fs::remove_file(folder.path().join("update.json")).unwrap();
}

fn is_there(newer: &Newer) -> bool {
    matches!(newer, Newer::Ready { .. } | Newer::ByHand { .. })
}

fn is_empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).map_or(true, |mut files| files.next().is_none())
}

#[test]
fn a_day_has_to_pass_between_two_looks() {
    let day = 24 * 60 * 60 * 1000;
    assert!(is_due(None, 5 * day));
    assert!(!is_due(Some(5 * day), 5 * day));
    assert!(!is_due(Some(5 * day), 6 * day - 1));
    assert!(is_due(Some(5 * day), 6 * day));
    // The clock was wrong, or is now. It must not have to come round to that day again.
    assert!(is_due(Some(9 * day), 5 * day));
}

#[test]
fn a_newer_version_is_fetched_quietly_and_waits_through_a_start() {
    let (folder, shop) = (Folder::new("update-newer"), Shop::open());
    shop.announce("9.9.9", package(b'n'), NEWER);
    let app = installed(&folder, &shop, Way::Itself);
    assert_eq!(app.newer(), Newer::Unknown);
    app.updates.look_if_due();
    let seen = app.until_ready();
    assert_eq!(seen[0], Newer::Looking);
    assert!(seen.iter().any(|newer| matches!(newer, Newer::Fetching { .. })), "{seen:?}");
    assert_eq!(seen.last(), Some(&Newer::Ready { version: "9.9.9".to_string() }));
    assert_eq!(shop.asked_for(), ["/latest.json", "/app"]);
    assert_eq!(app.restarted.load(Ordering::SeqCst), 0, "only the person starts it again");

    // It is there at the next start, and nobody is asked: it is the same day.
    let again = installed(&folder, &shop, Way::Itself);
    assert_eq!(again.newer(), Newer::Ready { version: "9.9.9".to_string() });
    again.updates.look_if_due();
    assert_eq!(shop.asked_for(), [""; 0]);

    // The next day it is asked for again, and not fetched a second time.
    forget_the_day(&folder);
    let next_day = installed(&folder, &shop, Way::Itself);
    next_day.updates.look_if_due();
    wait("a look", || looked_at(&folder).is_some());
    assert_eq!(shop.asked_for(), ["/latest.json"]);
    assert_eq!(next_day.newer(), Newer::Ready { version: "9.9.9".to_string() });
}

#[test]
fn a_version_that_is_ready_stays_so_when_the_next_look_fails() {
    for way in [Way::Itself, Way::Person] {
        let (folder, shop) = (Folder::new("update-stays"), Shop::open());
        shop.announce("9.9.9", package(b'n'), NEWER);
        let app = installed(&folder, &shop, way);
        app.updates.look_if_due();
        app.until("the news", is_there);
        shop.put("latest.json", b"<html>".to_vec());
        forget_the_day(&folder);
        app.updates.look_if_due();
        wait("a look", || looked_at(&folder).is_some());
        assert!(is_there(&app.newer()), "{:?}", app.newer());
        assert!(is_there(&installed(&folder, &shop, way).newer()), "also at the next start");
    }
}

/// A release that turned out bad was taken back.
#[test]
fn a_version_that_was_withdrawn_is_offered_no_more() {
    for way in [Way::Itself, Way::Person] {
        let (folder, shop) = (Folder::new("update-withdrawn"), Shop::open());
        shop.announce("9.9.9", package(b'n'), NEWER);
        let app = installed(&folder, &shop, way);
        app.updates.look_if_due();
        app.until("the news", is_there);
        shop.announce("0.1.0", package(b'o'), OLDER);
        forget_the_day(&folder);
        app.updates.look_if_due();
        app.until("the other news", |newer| *newer == Newer::Newest);
        assert!(is_empty(&folder.path().join("update")));
        assert_eq!(installed(&folder, &shop, way).newer(), Newer::Newest);
    }
}

#[test]
fn only_a_copy_that_was_installed_is_replaced() {
    let program = |path: &str| is_in_application(PathBuf::from(path));
    assert!(program("/Applications/Read Aloud.app/Contents/MacOS/read-aloud"));
    assert!(!program("/Users/ada/read-aloud/target/release/read-aloud"));
    assert!(!program("/Users/ada/Contents/MacOS/read-aloud"));
    // A test is in no installer, whatever the system.
    assert_eq!(Way::of_this_copy(&Env::default()), Way::Off);
}

#[cfg(target_os = "linux")]
#[test]
fn an_appimage_replaces_itself_and_a_package_does_not() {
    let mut env = Env::default();
    env.appimage = None;
    assert_eq!(Way::of(Some(BundleType::AppImage), &env), Way::Off, "somebody has unpacked it");
    assert_eq!(Way::of(Some(BundleType::Deb), &env), Way::Person);
    assert_eq!(Way::of(None, &env), Way::Off);
    env.appimage = Some("/home/ada/Read Aloud.AppImage".into());
    assert_eq!(Way::of(Some(BundleType::AppImage), &env), Way::Itself);
}

#[test]
fn what_is_sent_is_the_address_and_nothing_about_anybody() {
    let (folder, shop) = (Folder::new("update-sent"), Shop::open());
    shop.announce("9.9.9", package(b'n'), NEWER);
    shop.put("elsewhere", package(b'n'));
    shop.put("app", b"to: elsewhere".to_vec());
    let app = installed(&folder, &shop, Way::Itself);
    app.updates.look_if_due();
    app.until_ready();
    let host = format!("host: {}", shop.address.trim_start_matches("http://"));
    let asked = shop.asked.lock().unwrap();
    let small = |lines: &Asked| lines.iter().map(|line| line.to_lowercase()).collect::<Vec<_>>();
    assert_eq!(
        small(&asked[0]),
        ["get /latest.json http/1.1", "accept: application/json", &host, "user-agent: read-aloud"]
    );
    let accept = "accept: application/octet-stream";
    assert_eq!(small(&asked[1]), ["get /app http/1.1", accept, &host, "user-agent: read-aloud"]);
    // Nor is the other address told where it was given.
    assert_eq!(small(&asked[2]), ["get /elsewhere http/1.1", accept, &host, "user-agent: read-aloud"]);
}

#[test]
fn the_same_version_and_an_older_one_are_nothing_new() {
    for version in ["0.1.0", "0.0.1"] {
        let (folder, shop) = (Folder::new("update-same"), Shop::open());
        shop.announce(version, package(b'o'), OLDER);
        let app = installed(&folder, &shop, Way::Itself);
        app.updates.look_if_due();
        app.until("an answer", |newer| *newer == Newer::Newest);
        assert_eq!(shop.asked_for(), ["/latest.json"]);
        // That answer is still the last one at the next start.
        assert_eq!(installed(&folder, &shop, Way::Itself).newer(), Newer::Newest);
    }
}

#[test]
fn an_older_version_that_is_announced_as_a_newer_one_is_refused() {
    let (folder, shop) = (Folder::new("update-older"), Shop::open());
    // The signature is right, and says what it was made for.
    shop.announce("9.9.9", package(b'o'), OLDER);
    let app = installed(&folder, &shop, Way::Itself);
    app.updates.look_if_due();
    let problem = app.until_failed();
    assert_eq!(problem.kind, ProblemKind::Damaged);
    assert!(problem.detail.contains("signed for version 0.0.1"), "{problem}");
    assert!(is_empty(&folder.path().join("update")));
}

#[test]
fn a_file_with_a_wrong_signature_is_thrown_away() {
    // Signed by somebody else; and another file than the one that was signed.
    for (bytes, signature) in [(package(b'n'), STRANGERS), (package(b'x'), NEWER)] {
        let (folder, shop) = (Folder::new("update-wrong"), Shop::open());
        shop.announce("9.9.9", bytes, signature);
        let app = installed(&folder, &shop, Way::Itself);
        app.updates.look_if_due();
        assert_eq!(app.until_failed().kind, ProblemKind::Damaged);
        assert!(is_empty(&folder.path().join("update")));
        assert!(app.updates.restart().is_err());
        assert_eq!(app.restarted.load(Ordering::SeqCst), 0);
        // It would be the same file an hour later. Tomorrow is soon enough.
        assert!(looked_at(&folder).is_some());
    }
}

#[test]
fn being_offline_is_not_a_look() {
    let folder = Folder::new("update-offline");
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let mut shop = Shop::open();
    shop.address = format!("http://{nobody}");
    let app = installed(&folder, &shop, Way::Itself);
    app.updates.look_if_due();
    assert_eq!(app.until_failed().kind, ProblemKind::Offline);
    assert_eq!(looked_at(&folder), None);
}

#[test]
fn an_address_that_has_nothing_is_a_look() {
    let (folder, shop) = (Folder::new("update-nothing"), Shop::open());
    let app = installed(&folder, &shop, Way::Itself);
    app.updates.look_if_due();
    assert_eq!(app.until_failed().kind, ProblemKind::Other);
    assert!(looked_at(&folder).is_some());
    // The person may ask whenever they like.
    app.updates.look().unwrap();
    app.until_failed();
    assert_eq!(shop.asked_for(), ["/latest.json", "/latest.json"]);
}

/// Whoever hears the answer may ask again in that very moment, and is not passed over.
#[test]
fn another_look_may_begin_as_soon_as_the_last_one_is_answered() {
    let (folder, shop) = (Folder::new("update-again"), Shop::open());
    let app = installed(&folder, &shop, Way::Itself);
    let updates = Arc::downgrade(&app.updates);
    *app.hearing.lock().unwrap() = Some(Box::new(move || updates.upgrade().unwrap().look().unwrap()));
    app.updates.look().unwrap();
    app.until_failed();
    app.until_failed();
    assert_eq!(shop.asked_for(), ["/latest.json", "/latest.json"]);
}

#[test]
fn where_the_person_installs_it_nothing_is_fetched() {
    let (folder, shop) = (Folder::new("update-by-hand"), Shop::open());
    shop.announce("9.9.9", package(b'n'), NEWER);
    let app = installed(&folder, &shop, Way::Person);
    app.updates.look_if_due();
    let there = Newer::ByHand { version: "9.9.9".to_string(), problem: None };
    app.until("the news", |newer| *newer == there);
    assert_eq!(shop.asked_for(), ["/latest.json"]);
    assert_eq!(installed(&folder, &shop, Way::Person).newer(), there, "also at the next start");
}

#[test]
fn a_copy_that_was_not_installed_asks_nobody() {
    let (folder, shop) = (Folder::new("update-off"), Shop::open());
    let app = installed(&folder, &shop, Way::Off);
    app.updates.look_if_due();
    assert!(app.updates.look().is_err());
    assert_eq!(app.newer(), Newer::Off);
    assert_eq!(shop.asked_for(), [""; 0]);
}

/// Elsewhere the plugin starts an installer, or wants a Mac's application.
#[cfg(target_os = "linux")]
#[test]
fn it_takes_the_place_of_the_app_when_the_person_says_so() {
    let (folder, shop) = (Folder::new("update-place"), Shop::open());
    shop.announce("9.9.9", package(b'n'), NEWER);
    let app = installed(&folder, &shop, Way::Itself);
    assert!(app.updates.restart().is_err(), "there is nothing yet");
    app.updates.look_if_due();
    app.until_ready();
    app.updates.restart().unwrap();
    wait("the restart", || app.restarted.load(Ordering::SeqCst) == 1);
    assert_eq!(app.newer(), Newer::Restarting { version: "9.9.9".to_string() });
    let program = std::fs::read(folder.path().join("Read Aloud.AppImage")).unwrap();
    assert_eq!(program, package(b'n'));

    // Started again it is the newest, and does not ask to be told: it was, today.
    shop.asked_for();
    let newer = installed_as("9.9.9", &folder, &shop, Way::Itself);
    assert_eq!(newer.newer(), Newer::Newest);
    newer.updates.look_if_due();
    assert_eq!(shop.asked_for(), [""; 0]);
    assert!(is_empty(&folder.path().join("update")));
    assert_eq!(installed_as("9.9.9", &folder, &shop, Way::Itself).newer(), Newer::Newest);
}

/// The same check comes again before it is put in place: the file lay about for days.
#[test]
fn a_file_that_was_changed_while_it_waited_is_thrown_away() {
    let (folder, shop) = (Folder::new("update-changed"), Shop::open());
    shop.announce("9.9.9", package(b'n'), NEWER);
    let app = installed(&folder, &shop, Way::Itself);
    app.updates.look_if_due();
    app.until_ready();
    std::fs::write(folder.path().join("update").join("package"), package(b'x')).unwrap();
    app.updates.restart().unwrap();
    assert_eq!(app.until_failed().kind, ProblemKind::Damaged);
    assert!(is_empty(&folder.path().join("update")));
    let program = std::fs::read(folder.path().join("Read Aloud.AppImage")).unwrap();
    assert_eq!(program, b"the old one");
}

/// Where the app's folder belongs to an administrator.
#[cfg(target_os = "linux")]
#[test]
fn where_it_cannot_be_put_in_place_the_person_is_told_where_to_get_it() {
    let (folder, shop) = (Folder::new("update-stuck"), Shop::open());
    shop.announce("9.9.9", package(b'n'), NEWER);
    let app = installed(&folder, &shop, Way::Itself);
    app.updates.look_if_due();
    app.until_ready();
    std::fs::remove_file(folder.path().join("Read Aloud.AppImage")).unwrap();
    app.updates.restart().unwrap();
    app.until(
        "the news",
        |newer| matches!(newer, Newer::ByHand { version, problem: Some(_) } if version == "9.9.9"),
    );
    assert_eq!(app.restarted.load(Ordering::SeqCst), 0);
}
