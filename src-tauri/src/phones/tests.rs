//! The server as a phone's browser meets it, over real connections on this computer.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::sync::Weak;

use serde_json::{Value, json};

use super::*;
use crate::contract::{EntryState, Phones as Told, Place, Playback};
use crate::quality::tests as quality;
use crate::testing::{Folder, Stage, stage};

const PATIENCE: Duration = Duration::from_secs(20);
const TEXT: &str = "The Notebook\n\nOne. Two. Three.";

struct House {
    phones: Arc<Phones>,
    stage: Stage,
}

fn house(folder: &Folder) -> House {
    house_with(folder, stage(folder))
}

fn house_with(folder: &Folder, stage: Stage) -> House {
    let screens: Screens = Box::new(|name| {
        let (bytes, kind) = match name {
            "assets/index-1a.js" => ("let app;", "text/javascript"),
            // As Tauri does with a name it does not have.
            _ => ("<!doctype html>", "text/html"),
        };
        Some(Screen { bytes: bytes.into(), kind: kind.to_string() })
    });
    let places =
        Places { remembered: folder.path().join("phones.json"), listen: Ipv4Addr::LOCALHOST.into(), port: 0 };
    let phones = Arc::new(Phones::start(stage.session.clone(), screens, stage.tell.clone(), places).unwrap());
    stage.phones.set(Arc::downgrade(&phones)).unwrap_or_else(|_: Weak<Phones>| panic!("there are some"));
    House { phones, stage }
}

impl House {
    fn address(&self) -> String {
        let Listening::On { address: Some(address), .. } = self.phones.state().listening else {
            panic!("{:?}", self.phones.state())
        };
        address.strip_prefix("http://").unwrap().to_string()
    }

    /// What the picture on the screen says after the address.
    fn code(&self) -> String {
        let address = format!("http://{}", self.address());
        let link = lock(&self.phones.inner.code).as_ref().expect("there is a code").link(&address);
        link.strip_prefix(&format!("{address}/#pair=")).unwrap().to_string()
    }

    fn stranger(&self) -> Browser {
        Browser { address: self.address(), cookie: None }
    }

    /// A phone that has been let in.
    fn phone(&self) -> Browser {
        self.phones.new_code().unwrap();
        let mut phone = self.stranger();
        let reply = phone.pair(&self.code());
        assert_eq!(reply.status, 204);
        phone.cookie = Some(reply.header("set-cookie").split(';').next().unwrap().to_string());
        phone
    }

    fn told(&self, what: &str, wanted: impl Fn(&Told) -> bool) {
        self.stage.until(what, |event| matches!(event, Event::Phones(phones) if wanted(phones)));
    }
}

#[derive(Clone)]
struct Browser {
    address: String,
    cookie: Option<String>,
}

#[derive(Debug)]
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(known, _)| known == name).map_or("", |(_, value)| value)
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|error| panic!("{error}: {self:?}"))
    }
}

impl Browser {
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(&self.address).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream
    }

    /// Exactly these headers, and the length of the body.
    fn send(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> BufReader<TcpStream> {
        let mut stream = self.connect();
        let mut head = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
        for (name, value) in headers {
            head += &format!("{name}: {value}\r\n");
        }
        if !body.is_empty() {
            head += &format!("Content-Length: {}\r\n", body.len());
        }
        stream.write_all((head + "\r\n").as_bytes()).unwrap();
        // All of it, before anything is read, as browsers do.
        stream.write_all(body).expect("a request is taken whole, also one that is refused");
        BufReader::new(stream)
    }

    fn with_cookie<'a>(&'a self, headers: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut headers = headers.to_vec();
        headers.push(("Host", &self.address));
        headers.extend(self.cookie.as_deref().map(|cookie| ("Cookie", cookie)));
        headers
    }

    fn get(&self, path: &str, headers: &[(&str, &str)]) -> Reply {
        read_reply(self.send("GET", path, &self.with_cookie(headers), b""))
    }

    fn post(&self, path: &str, kind: &str, more: &[(&str, &str)], body: &[u8]) -> Reply {
        let origin = format!("http://{}", self.address);
        let mut headers = self.with_cookie(more);
        headers.extend([("Origin", &*origin), ("Content-Type", kind)]);
        read_reply(self.send("POST", path, &headers, body))
    }

    fn ask(&self, command: &str, sent: Value) -> Reply {
        self.post(&format!("/api/{command}"), "application/json", &[], sent.to_string().as_bytes())
    }

    /// The answer to a command that is not refused.
    fn told(&self, command: &str, sent: Value) -> Value {
        let reply = self.ask(command, sent);
        assert_eq!(reply.status, 200, "{command}: {reply:?}");
        assert_eq!(reply.header("content-type"), "application/json");
        reply.json()
    }

    fn pair(&self, code: &str) -> Reply {
        let sent = json!({"code": code, "kind": "iphone"}).to_string();
        self.post("/pair", "application/json", &[], sent.as_bytes())
    }

    fn listen(&self) -> Listener {
        let mut reader = self.send("GET", "/events", &self.with_cookie(&[]), b"");
        let head = read_head(&mut reader);
        assert_eq!((head.status, head.header("content-type")), (200, "text/event-stream"), "{head:?}");
        Listener(reader)
    }
}

fn read_head(reader: &mut BufReader<TcpStream>) -> Reply {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let status = line.split(' ').nth(1).unwrap_or_else(|| panic!("no answer: {line:?}")).parse().unwrap();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).unwrap();
        let Some((name, value)) = line.trim_end().split_once(": ") else { break };
        headers.push((name.to_ascii_lowercase(), value.to_string()));
    }
    Reply { status, headers, body: Vec::new() }
}

/// The answer to a request that said `Connection: close`: as long as it says it is, and then
/// the end of the connection. A reset in place of the end is what loses answers on some systems.
fn read_reply(mut reader: BufReader<TcpStream>) -> Reply {
    let mut reply = read_head(&mut reader);
    let length = match reply.header("content-length") {
        "" => 0,
        length => length.parse().unwrap(),
    };
    reply.body = vec![0; length];
    reader.read_exact(&mut reply.body).unwrap();
    let after = reader.read(&mut [0; 1]).expect("the connection ends, and is not cut off");
    assert_eq!(after, 0, "nothing comes after the answer");
    reply
}

struct Listener(BufReader<TcpStream>);

impl Listener {
    /// The next message, or `None` when there will be none any more.
    fn next(&mut self) -> Option<(String, Value)> {
        let mut name = String::new();
        let mut line = String::new();
        // A sign of life comes every now and then, so that reading alone never times out.
        let deadline = Instant::now() + PATIENCE;
        loop {
            assert!(Instant::now() < deadline, "waited for news");
            line.clear();
            if self.0.read_line(&mut line).unwrap() == 0 {
                return None;
            }
            if let Some(told) = line.strip_prefix("event: ") {
                name = told.trim_end().to_string();
            } else if let Some(value) = line.strip_prefix("data: ") {
                return Some((name, serde_json::from_str(value).unwrap()));
            }
        }
    }

    fn until(&mut self, wanted: impl Fn(&str, &Value) -> bool) -> Value {
        loop {
            let (name, value) = self.next().expect("there is more to come");
            if wanted(&name, &value) {
                return value;
            }
        }
    }
}

fn add_text(house: &House, text: &str) -> DocumentId {
    house.stage.session.add_text(text.to_string(), None).unwrap().id
}

/// Paragraphs that are each a piece of their own.
fn long(paragraphs: usize) -> String {
    let paragraph = |number| format!("Number {number} {}.", "and so on ".repeat(30).trim_end());
    (0..paragraphs).map(paragraph).collect::<Vec<_>>().join("\n\n")
}

const fn place(chapter: usize, sentence: usize) -> Place {
    Place { chapter, sentence }
}

#[test]
fn it_is_off_until_it_is_turned_on_and_stays_as_it_was_left() {
    let folder = Folder::new("phones-on");
    let port = {
        let house = house(&folder);
        assert_eq!(house.phones.state().listening, Listening::Off);
        assert!(house.phones.new_code().is_err());
        house.phones.turn(true).unwrap();
        house.told("a code", |phones| matches!(phones.listening, Listening::On { code: Some(_), .. }));
        assert_eq!(house.stranger().get("/", &[]).status, 200);
        house.address()
    };
    assert!(TcpStream::connect(&port).is_err(), "it ends with the app");
    let port = {
        let house = house(&folder);
        let Listening::On { address: Some(_), code } = house.phones.state().listening else {
            panic!("it is on")
        };
        assert_eq!(code, None, "nobody has asked for one");
        assert_eq!(house.stranger().get("/", &[]).status, 200);
        let address = house.address();
        assert_eq!(address, port, "a page that a phone has kept still leads here");
        house.phones.turn(false).unwrap();
        house.told("the end of it", |phones| phones.listening == Listening::Off);
        assert!(TcpStream::connect(&address).is_err(), "nobody is listened to when it returns");
        house.phones.turn(false).unwrap();
        address
    };
    let house = house(&folder);
    assert_eq!(house.phones.state().listening, Listening::Off);
    assert!(TcpStream::connect(port).is_err());
}

#[test]
fn a_door_that_something_else_has_is_left_to_it() {
    let folder = Folder::new("phones-taken");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    std::fs::write(folder.path().join("phones.json"), format!(r#"{{"port": {port}}}"#)).unwrap();
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    assert_ne!(house.address(), format!("127.0.0.1:{port}"));
    assert_eq!(house.stranger().get("/", &[]).status, 200);
}

#[test]
fn a_code_lets_one_phone_in_and_no_second_one() {
    let folder = Folder::new("phones-pair");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let code = house.code();
    let reply = house.stranger().pair(&code);
    assert_eq!(reply.status, 204);
    let cookie = reply.header("set-cookie");
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"), "{cookie}");
    let phone = Browser { cookie: cookie.split(';').next().map(str::to_string), ..house.stranger() };
    assert_eq!(phone.told("setup", json!({}))["state"], "needed");
    house.told("the phone", |phones| {
        phones.paired.len() == 1
            && phones.paired[0].kind == PhoneKind::Iphone
            && matches!(phones.listening, Listening::On { code: None, .. })
    });

    assert_eq!(house.stranger().pair(&code).status, 403, "it has been used");
    house.phones.new_code().unwrap();
    assert_ne!(house.code(), code);
    assert_eq!(house.stranger().pair(&code).status, 403, "and the next one is another");
    assert_eq!(house.stranger().pair(&house.code()).status, 204);
    let secret = phone.cookie.unwrap().split_once('=').unwrap().1.to_string();
    let written = std::fs::read_to_string(folder.path().join("phones.json")).unwrap();
    assert!(!written.contains(&secret), "the computer does not keep what lets a phone in");
}

#[test]
fn a_code_dies_after_ten_minutes_and_after_a_few_wrong_tries() {
    let folder = Folder::new("phones-code");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    lock(&house.phones.inner.code).as_mut().unwrap().good_until = Instant::now();
    assert!(matches!(house.phones.state().listening, Listening::On { code: None, .. }), "it is not shown");
    assert_eq!(house.stranger().pair(&house.code()).status, 403);

    house.phones.new_code().unwrap();
    let code = house.code();
    for _ in 0..4 {
        assert_eq!(house.stranger().pair("0123").status, 403);
    }
    assert!(matches!(house.phones.state().listening, Listening::On { code: Some(_), .. }));
    assert_eq!(house.stranger().pair("0123").status, 403);
    assert_eq!(house.stranger().pair(&code).status, 403);
    assert!(house.phones.state().paired.is_empty());
}

#[test]
fn whoever_was_not_let_in_gets_the_screens_and_nothing_else() {
    let folder = Folder::new("phones-stranger");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let id = add_text(&house, TEXT);
    let stranger = house.stranger();
    let page = stranger.get("/", &[]);
    assert_eq!(
        (page.status, &*page.body, page.header("cache-control")),
        (200, &b"<!doctype html>"[..], "no-cache")
    );
    let script = stranger.get("/assets/index-1a.js", &[]);
    assert_eq!((script.status, script.header("content-type")), (200, "text/javascript"));
    assert_eq!(stranger.get("/assets/other.js", &[]).status, 404, "the page is no script");

    let no_such = Browser { cookie: Some(format!("readaloud_phone={}", "0".repeat(64))), ..stranger.clone() };
    let empty = Browser { cookie: Some("readaloud_phone=".to_string()), ..stranger.clone() };
    for browser in [&stranger, &no_such, &empty] {
        for command in [
            "setup",
            "start_setup",
            "voices",
            "voice",
            "speed",
            "library",
            "add_text",
            "add_story",
            "add_file",
            "add_link",
            "retry",
            "rename",
            "remove",
            "open",
            "view",
            "pieces",
            "piece",
            "heard",
            "no_such_command",
        ] {
            assert_eq!(browser.ask(command, json!({"id": id})).status, 401, "{command}");
        }
        for path in ["/events", "/audio/0", "/sample/af_heart", "/phones.json", "/anything"] {
            assert_eq!(browser.get(path, &[]).status, 401, "{path}");
        }
    }
    assert_eq!(house.stage.session.library().unwrap().entries.len(), 1);
}

#[test]
fn every_answer_says_what_the_page_may_do_and_that_it_is_not_to_be_kept() {
    let folder = Folder::new("phones-headers");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let answers = [
        house.stranger().get("/", &[]),
        house.stranger().get("/nowhere", &[]),
        phone.ask("library", json!({})),
        phone.ask("open", json!({"id": 99})),
        phone.get("/sample/af_heart", &[]),
    ];
    for reply in &answers {
        assert_eq!(reply.header("x-content-type-options"), "nosniff");
        assert_eq!(reply.header("referrer-policy"), "no-referrer");
        let policy = reply.header("content-security-policy");
        assert!(policy.contains("default-src 'none'") && !policy.contains("unsafe"), "{policy}");
    }
    assert_eq!(answers.each_ref().map(|reply| reply.status), [200, 401, 200, 422, 200]);
    assert_eq!(
        (answers[2].header("cache-control"), answers[3].header("cache-control")),
        ("no-store", "no-store")
    );
    assert_eq!(answers[3].json()["kind"], "other");
}

#[test]
fn a_request_that_is_not_from_our_own_page_is_refused_also_with_the_cookie() {
    let folder = Folder::new("phones-origin");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let cookie = phone.cookie.clone().unwrap();
    let ours = format!("http://{}", phone.address);
    let status = |method: &str, path: &str, host: &str, origin: Option<&str>| {
        let mut headers = vec![("Host", host), ("Cookie", &cookie), ("Content-Type", "application/json")];
        headers.extend(origin.map(|origin| ("Origin", origin)));
        let body: &[u8] = if method == "POST" { b"{}" } else { b"" };
        read_reply(phone.send(method, path, &headers, body)).status
    };
    assert_eq!(status("POST", "/api/library", &phone.address, Some(&ours)), 200);
    assert_eq!(status("POST", "/api/library", &phone.address, None), 403);
    assert_eq!(status("POST", "/api/library", &phone.address, Some("http://evil.example")), 403);
    // A name on the internet that leads to this address.
    assert_eq!(status("POST", "/api/library", "evil.example", Some("http://evil.example")), 403);
    assert_eq!(status("GET", "/", "evil.example", None), 403);
    assert_eq!(status("GET", "/", "localhost", None), 403);
    assert_eq!(status("DELETE", "/api/library", &phone.address, Some(&ours)), 405);
    assert_eq!(status("GET", "/api/library", &phone.address, None), 404, "it is asked for with POST only");
}

#[test]
fn a_phone_that_is_forgotten_is_out_at_once_and_the_others_stay() {
    let folder = Folder::new("phones-forget");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let (first, second) = (house.phone(), house.phone());
    let mut listener = first.listen();
    listener.until(|name, _| name == "library");
    let id = add_text(&house, &long(3));
    let asked = {
        house.stage.engine.think(true);
        let outlines = first.told("pieces", json!({"id": id, "voice": "af_heart", "speed": 1}));
        let path = format!("/audio/{}", outlines[0]["id"].as_str().unwrap());
        first.send("GET", &path, &first.with_cookie(&[]), b"")
    };
    let paired = house.phones.state().paired;
    assert_eq!(paired.len(), 2);
    house.phones.forget(paired[1].id).unwrap();
    while listener.next().is_some() {}
    assert_eq!(first.ask("library", json!({})).status, 401);
    assert_eq!(second.ask("library", json!({})).status, 200);
    house.stage.engine.think(false);
    assert_eq!(read_reply(asked).status, 401, "nor what it waited for");
    assert_eq!(house.phones.state().paired, paired[..1]);
}

#[test]
fn a_phone_sees_the_library_and_can_change_it() {
    let folder = Folder::new("phones-library");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let mut listener = phone.listen();
    assert_eq!(listener.next().unwrap().0, "setup");
    let (name, library) = listener.next().unwrap();
    assert_eq!((name.as_str(), &library["entries"]), ("library", &json!([])));

    let entry = phone.told("add_text", json!({"text": TEXT}));
    assert_eq!((&entry["title"], &entry["state"]), (&json!("The Notebook"), &json!("ready")));
    listener.until(|name, library| name == "library" && library["entries"][0]["title"] == "The Notebook");
    assert_eq!(phone.ask("add_text", json!({"text": "?!"})).json()["kind"], "no-words");
    phone.told("rename", json!({"id": entry["id"], "title": "Mine"}));
    listener.until(|name, library| name == "library" && library["entries"][0]["title"] == "Mine");

    let file =
        phone.post("/api/add_file", "application/octet-stream", &[("name", "Caf%C3%A9.txt")], b"Dear Ruth.");
    assert_eq!((file.status, &file.json()["title"]), (200, &json!("Caf\u{e9}")));
    listener.until(|name, library| name == "library" && library["entries"][0]["state"] == "ready");
    assert_eq!(phone.told("add_story", json!({}))["source"], "Read Aloud");

    phone.told("remove", json!({"id": entry["id"]}));
    listener.until(|name, library| name == "library" && library["entries"].as_array().unwrap().len() == 2);
    assert_eq!(
        phone.told("library", json!({})),
        serde_json::to_value(house.stage.session.library().unwrap()).unwrap()
    );
    assert_eq!(phone.told("voices", json!({})).as_array().unwrap().len(), 12);
    assert_eq!(
        (phone.told("voice", json!({})), phone.told("speed", json!({}))),
        (json!("af_heart"), json!(1.0))
    );
}

#[test]
fn a_link_from_a_phone_is_kept_as_one() {
    let folder = Folder::new("phones-link");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    // This very server is on this computer, where a link from a phone must not lead.
    let url = format!("http://{}/", house.address());
    let id = house.phone().told("add_link", json!({"url": url}))["id"].as_i64().unwrap();
    let failed = |stage: &Stage| {
        let entries = stage.session.library().unwrap().entries;
        matches!(&entries[0].state, EntryState::Failed { problem } if problem.detail.contains("not on the public"))
    };
    house.stage.wait("it to fail", failed);
    house.stage.session.retry(id, readaloud_library::Device::Computer).unwrap();
    house.stage.wait("it to fail again", failed);
}

#[test]
fn what_is_too_large_or_not_what_it_should_be_is_refused() {
    let folder = Folder::new("phones-bounds");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let origin = format!("http://{}", phone.address);
    let stated = |path: &str, kind: &str, length: &str| {
        let mut headers = phone.with_cookie(&[("Content-Type", kind), ("Content-Length", length)]);
        headers.push(("Origin", &origin));
        read_reply(phone.send("POST", path, &headers, b"")).status
    };
    // Refused by what it says of itself, before any of it has come.
    assert_eq!(stated("/api/rename", "application/json", "65537"), 413);
    assert_eq!(stated("/api/add_text", "application/json", "41943041"), 413);
    assert_eq!(stated("/api/add_file", "application/octet-stream", "268435457"), 413);
    assert_eq!(phone.post("/api/library", "text/plain", &[], b"{}").status, 415);
    assert_eq!(phone.post("/api/library", "application/json", &[], b"not json").status, 422);
    assert_eq!(phone.ask("no_such_command", json!({})).status, 404);
    // What is saved is written on this computer's disk, and is asked for there only.
    for command in ["start_saving", "saving_plan", "choose_saving_folder", "show_saved"] {
        assert_eq!(phone.ask(command, json!({"id": 1, "title": "x"})).status, 404, "{command}");
    }
    // More than it says is not read, and one that does not say is stopped.
    let mut chunked = phone.connect();
    let cookie = phone.cookie.as_deref().unwrap();
    write!(
        chunked,
        "POST /api/rename HTTP/1.1\r\nHost: {}\r\nOrigin: {origin}\r\nCookie: {cookie}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n",
        phone.address
    )
    .unwrap();
    // As much as there may be, and one byte more.
    let most = format!("4000\r\n{}\r\n", " ".repeat(0x4000)).repeat(4);
    chunked.write_all(most.as_bytes()).unwrap();
    chunked.write_all(b"1\r\n \r\n").unwrap();
    assert_eq!(read_reply(BufReader::new(chunked)).status, 413);
    let header = "x".repeat(16 * 1024);
    assert_eq!(phone.get("/", &[("X-Large", &header)]).status, 431);
}

/// Requests that are refused before their body has been read, with one that is larger than what
/// the systems of both sides hold for a connection. The phone reads nothing until it has sent
/// everything.
#[test]
fn a_refused_upload_is_taken_and_its_answer_arrives_whole() {
    let folder = Folder::new("phones-refused");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let (phone, stranger) = (house.phone(), house.stranger());
    let bytes = vec![b' '; 12 * 1024 * 1024];
    let file = "application/octet-stream";
    let name = [("name", "scan.pdf")];
    let from_elsewhere = |method: &str| {
        let headers = phone.with_cookie(&[("Origin", "http://evil.example"), ("Content-Type", file)]);
        read_reply(phone.send(method, "/api/add_file", &headers, &bytes)).status
    };
    assert_eq!(stranger.post("/api/add_file", file, &name, &bytes).status, 401, "it was never let in");
    assert_eq!(stranger.post("/nowhere", file, &[], &bytes).status, 401);
    assert_eq!(phone.post("/nowhere", file, &[], &bytes).status, 404);
    assert_eq!(from_elsewhere("POST"), 403);
    assert_eq!(from_elsewhere("PUT"), 405);
    assert_eq!(phone.post("/api/add_file", "text/plain", &name, &bytes).status, 415);
    assert_eq!(
        phone.post("/api/rename", "application/json", &[], &bytes).status,
        413,
        "it says it is too large"
    );
    assert_eq!(stranger.post("/pair", "application/json", &[], &bytes).status, 413);

    // One that does not say how large it is, and one whose headers are too large.
    let mut chunk = format!("{:x}\r\n", bytes.len()).into_bytes();
    chunk.extend_from_slice(&bytes);
    chunk.extend_from_slice(b"\r\n0\r\n\r\n");
    let origin = format!("http://{}", phone.address);
    let headers =
        [("Origin", &*origin), ("Content-Type", "application/json"), ("Transfer-Encoding", "chunked")];
    let mut sent = phone.send("POST", "/api/rename", &phone.with_cookie(&headers), b"");
    sent.get_mut().write_all(&chunk).expect("it is taken whole");
    assert_eq!(read_reply(sent).status, 413);
    let header = "x".repeat(4 * 1024 * 1024);
    assert_eq!(stranger.get("/", &[("X-Large", &header)]).status, 431);

    // After all that a file that is welcome is still taken.
    assert_eq!(phone.post("/api/add_file", file, &[("name", "a.txt")], b"Dear Ruth.").status, 200);
}

/// The head and the body of a request are two packets as often as not, and a request that is
/// refused is refused by its head. Here the body always comes after the answer.
#[test]
fn a_small_body_that_comes_after_the_refusal_does_not_cut_the_answer_off() {
    let folder = Folder::new("phones-late");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let (phone, stranger) = (house.phone(), house.stranger());
    let ours = format!("http://{}", phone.address);
    let late = |browser: &Browser, path: &str, origin: &str, kind: &str, length: usize| {
        let length_said = length.to_string();
        let headers = [("Origin", origin), ("Content-Type", kind), ("Content-Length", &*length_said)];
        let mut sent = browser.send("POST", path, &browser.with_cookie(&headers), b"");
        assert_eq!(sent.get_ref().peek(&mut [0; 1]).unwrap(), 1, "the answer does not wait for the body");
        for part in vec![b' '; length].chunks(1000) {
            sent.get_mut().write_all(part).expect("it is taken all the same");
        }
        read_reply(sent).status
    };
    let json = "application/json";
    for length in [2, 60_000] {
        assert_eq!(late(&stranger, "/api/setup", &ours, json, length), 401);
        assert_eq!(late(&phone, "/api/setup", "http://evil.example", json, length), 403);
        assert_eq!(late(&phone, "/api/setup", &ours, "text/plain", length), 415);
        assert_eq!(late(&phone, "/nowhere", &ours, json, length), 404);
    }
    assert_eq!(late(&phone, "/api/setup", &ours, json, 70_000), 413);
}

/// Nobody is read from without end: the answer is there from the start, and after some time or
/// some megabytes the connection is closed.
#[test]
fn whoever_never_stops_sending_is_answered_and_then_cut_off() {
    let folder = Folder::new("phones-endless");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let stranger = house.stranger();
    let origin = format!("http://{}", stranger.address);
    let headers =
        [("Origin", &*origin), ("Content-Type", "application/octet-stream"), ("Content-Length", "268435456")];
    let mut reader = stranger.send("POST", "/api/add_file", &stranger.with_cookie(&headers), b"");
    let mut writer = reader.get_ref().try_clone().unwrap();
    let sending = std::thread::spawn(move || {
        let part = vec![0; 64 * 1024];
        (0..4096).take_while(|_| writer.write_all(&part).is_ok()).count() * part.len()
    });
    let reply = read_head(&mut reader);
    assert_eq!((reply.status, reply.header("content-length")), (401, "0"));
    let sent = sending.join().unwrap();
    assert!((1024 * 1024..128 * 1024 * 1024).contains(&sent), "{sent} bytes were taken");
}

#[test]
fn one_guest_cannot_take_every_seat() {
    let folder = Folder::new("phones-seats");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let stranger = house.stranger();
    let mut idle: Vec<TcpStream> = (0..16).map(|_| stranger.connect()).collect();
    // Each of them is answered, so all of them are seated.
    for stream in &mut idle {
        write!(stream, "GET / HTTP/1.1\r\nHost: {}\r\n\r\n", stranger.address).unwrap();
        let mut first = [0; 12];
        stream.read_exact(&mut first).unwrap();
        assert_eq!(&first, b"HTTP/1.1 200");
    }
    let mut refused = stranger.connect();
    let _ = write!(refused, "GET / HTTP/1.1\r\nHost: {}\r\n\r\n", stranger.address);
    // Closed at the door with what it said unread: an end or a reset, as the system likes it.
    assert!(refused.read(&mut [0; 1]).map_or(true, |count| count == 0), "there is no answer");
    drop(idle);
    house.stage.wait("a free seat", |_| {
        let mut stream = stranger.connect();
        let _ = write!(stream, "GET / HTTP/1.1\r\nHost: {}\r\n\r\n", stranger.address);
        stream.read(&mut [0; 1]).is_ok_and(|count| count == 1)
    });
}

#[test]
fn a_piece_is_held_until_it_is_there_and_can_be_had_in_parts() {
    let folder = Folder::new("phones-audio");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let id = add_text(&house, &long(3));
    let outlines = phone.told("pieces", json!({"id": id, "voice": "bf_emma", "speed": 1.5}));
    assert_eq!(outlines.as_array().unwrap().len(), 3);
    assert_eq!(
        (&outlines[1]["chapter"], &outlines[1]["first"], &outlines[1]["count"]),
        (&json!(0), &json!(1), &json!(1))
    );
    let piece = outlines[0]["id"].as_str().unwrap();
    let path = format!("/audio/{piece}");

    house.stage.engine.think(true);
    let held = phone.send("GET", &path, &phone.with_cookie(&[]), b"");
    held.get_ref().set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    assert!(held.get_ref().peek(&mut [0; 1]).is_err(), "nothing is said while it is being made");
    house.stage.engine.think(false);
    held.get_ref().set_read_timeout(Some(PATIENCE)).unwrap();
    let whole = read_reply(held);
    assert_eq!(
        (whole.status, whole.header("content-type"), whole.header("accept-ranges")),
        (200, "audio/wav", "bytes")
    );
    assert_eq!(whole.header("content-length"), whole.body.len().to_string());
    assert_eq!(&whole.body[..4], b"RIFF");

    let part = phone.get(&path, &[("Range", "bytes=0-1")]);
    let length = whole.body.len();
    assert_eq!((part.status, part.header("content-range")), (206, &*format!("bytes 0-1/{length}")));
    assert_eq!((&*part.body, part.header("content-length")), (&whole.body[..2], "2"));
    let rest = phone.get(&path, &[("Range", "bytes=44-")]);
    assert_eq!((rest.status, &*rest.body), (206, &whole.body[44..]));
    let past = phone.get(&path, &[("Range", &format!("bytes={length}-"))]);
    assert_eq!((past.status, past.header("content-range")), (416, &*format!("bytes */{length}")));

    assert_eq!(phone.get(&format!("{path}?first=0"), &[]).body, whole.body);
    let times = phone.told("piece", json!({"piece": piece}));
    let samples = u64::try_from(length - 44).unwrap() / 2;
    assert_eq!(times["durationMs"], json!(samples), "a thousand samples are a second here");
    assert_eq!(times["sentences"][0]["words"][0]["start"], 0);
    assert_eq!(phone.get("/audio/0123", &[]).status, 404);
    assert_eq!(phone.ask("piece", json!({"piece": "0123"})).status, 422);
    for refused in
        [json!({"id": id, "voice": "../x", "speed": 1}), json!({"id": id, "voice": "af_heart", "speed": 3})]
    {
        assert_eq!(phone.ask("pieces", refused).status, 422);
    }
}

#[test]
fn a_sample_is_the_recording_that_comes_with_the_app_and_no_other_file() {
    let folder = Folder::new("phones-sample");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let sample = phone.get("/sample/bm_george", &[("Range", "bytes=0-3")]);
    assert_eq!((sample.status, &*sample.body), (206, &b"RIFF"[..]));
    for path in ["/sample/nobody", "/sample/../samples/bm_george", "/sample/..%2fbm_george", "/sample/"] {
        assert_eq!(phone.get(path, &[]).status, 404, "{path}");
    }
}

#[test]
fn when_another_quality_is_chosen_at_the_computer_the_pieces_have_other_names_and_the_same_places() {
    let folder = Folder::new("phones-quality");
    quality::put(&folder, "better/voice.bin", quality::FILE);
    let house = house_with(&folder, quality::desk(&folder).stage);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let mut news = phone.listen();
    let id = add_text(&house, &long(8));
    let pieces = || phone.told("pieces", json!({"id": id, "voice": "af_heart", "speed": 1}));
    let before = pieces();
    let piece = |pieces: &Value, at: usize| pieces[at]["id"].as_str().unwrap().to_string();
    let sample = phone.get("/sample/af_heart", &[]);
    assert_eq!(sample.header("cache-control"), "no-store");
    let first = phone.get(&format!("/audio/{}", piece(&before, 0)), &[]);

    house.stage.session.choose_quality("better").unwrap();
    news.until(|name, _| name == "quality");
    let after = pieces();
    assert_ne!(piece(&before, 0), piece(&after, 0), "a browser would take the old sound for the new");
    let places = |pieces: &Value| -> Vec<Value> {
        (pieces.as_array().unwrap().iter())
            .map(|piece| json!([piece["chapter"], piece["first"], piece["count"]]))
            .collect()
    };
    assert_eq!(places(&before), places(&after));
    // What it has names for from before can still be had, for a page that was not told yet.
    for pieces in [&before, &after] {
        assert_eq!(phone.get(&format!("/audio/{}", piece(pieces, 5)), &[]).status, 200);
    }
    assert_eq!(phone.get(&format!("/audio/{}", piece(&before, 0)), &[]).body, first.body);
    assert_ne!(phone.get("/sample/af_heart", &[]).body, sample.body);
    for command in ["quality", "choose_quality", "remove_quality"] {
        assert_eq!(phone.ask(command, json!({"id": "standard"})).status, 404, "it is the computer's");
    }
}

#[test]
fn with_another_set_of_voices_a_phone_goes_on_in_the_one_that_was_chosen_there_or_one_like_it() {
    let folder = Folder::new("phones-voices");
    let house = house_with(&folder, quality::desk_with_others(&folder, |_| {}).stage);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let id = add_text(&house, &long(8));
    let voice = |chosen: Value| phone.told("voice", json!({"chosen": chosen}));
    let pieces = |voice: &str| phone.told("pieces", json!({"id": id, "voice": voice, "speed": 1}));
    assert_eq!(phone.told("voice", json!({})), "af_heart", "as at the computer");
    assert_eq!(voice(json!(["o_bella", "bf_emma"])), "bf_emma");

    house.stage.session.choose_quality("others").unwrap();
    house.stage.wait("the others", |stage| stage.session.quality().using == "others");
    assert_eq!(voice(json!(["bm_lewis"])), "o_george");
    assert_eq!(voice(json!(["bm_lewis", "o_bella"])), "o_bella");
    assert_eq!(voice(json!(["../x"])), "o_bella", "as if nothing had been chosen");
    // A phone that has not heard of it yet asks for a voice of the set that was in use.
    assert_eq!(pieces("bm_lewis"), pieces("o_george"));
    assert_ne!(pieces("o_george"), pieces("o_bella"));
    let refused = phone.ask("pieces", json!({"id": id, "voice": "../x", "speed": 1}));
    assert_eq!(refused.status, 422);
}

#[test]
fn where_the_phone_has_come_to_is_where_the_computer_carries_on() {
    let folder = Folder::new("phones-place");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let (phone, other) = (house.phone(), house.phone());
    let (mut listener, mut others) = (phone.listen(), other.listen());
    let id = add_text(&house, TEXT);
    house.stage.session.open(id).unwrap();
    let document = phone.told("open", json!({"id": id}));
    assert_eq!((&document["sentence"], document["sentences"].as_array().unwrap().len()), (&json!(0), 4));

    phone.told("heard", json!({"id": id, "place": {"chapter": 0, "sentence": 2}}));
    house.stage.until("the place", |event| *event == Event::Playback(Playback::Idle(place(0, 2))));
    let told = others.until(|name, _| name == "heard");
    assert_eq!(told, json!({"id": id, "place": {"chapter": 0, "sentence": 2}}));
    assert_eq!(phone.told("view", json!({"id": id}))["sentence"], 2);
    house.stage.session.play(None);
    house.stage.until_playing(0, 2);

    // And the other way. The first thing the phone is told is not what it said itself.
    house.stage.end_sentence(2);
    house.stage.until_playing(0, 3);
    assert_eq!(listener.until(|name, _| name == "heard")["place"]["sentence"], 3);

    // While this computer reads aloud, a phone does not disturb it.
    phone.told("heard", json!({"id": id, "place": {"chapter": 0, "sentence": 1}}));
    assert!(
        matches!(house.stage.session.playback(), Playback::Playing(spoken) if spoken.place == place(0, 3))
    );
    phone.told("heard", json!({"id": id, "place": null}));
    let entries = house.stage.session.library().unwrap().entries;
    assert!(matches!(
        &entries[0].state,
        EntryState::Ready { progress: crate::contract::Progress::Finished, .. }
    ));
    assert_eq!(phone.ask("heard", json!({"id": id, "place": {"chapter": 0, "sentence": 9}})).status, 422);
}

#[test]
fn a_phone_hears_that_words_are_said_otherwise_and_not_which() {
    let folder = Folder::new("phones-words");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let id = add_text(&house, "Mr. Nguyen spoke.");
    let ask = json!({"id": id, "voice": "af_heart", "speed": 1});
    let before = phone.told("pieces", ask.clone());
    let mut news = phone.listen();
    house.stage.session.set_own_word("Nguyen", "win", None).unwrap();
    assert_eq!(news.until(|name, _| name == "words"), Value::Null);
    let after = phone.told("pieces", ask);
    assert_ne!(before[0]["id"], after[0]["id"], "its browser may still have the old sound");
    assert_eq!(before[0]["count"], after[0]["count"]);
    for command in ["own_words", "set_own_word", "forget_own_word", "hear_spelled"] {
        assert_eq!(phone.ask(command, json!({"word": "Nguyen", "said": "win"})).status, 404, "{command}");
    }
}

#[test]
fn a_document_that_is_opened_on_a_phone_does_not_change_what_the_computer_reads() {
    let folder = Folder::new("phones-apart");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let (here, there) = (add_text(&house, TEXT), add_text(&house, "Elsewhere. And on."));
    house.stage.session.open(here).unwrap();
    house.stage.session.play(None);
    house.stage.until_playing(0, 0);
    phone.told("open", json!({"id": there}));
    phone.told("heard", json!({"id": there, "place": {"chapter": 0, "sentence": 1}}));
    assert_eq!(house.stage.session.reading().map(|reading| reading.id), Some(here));
    assert!(matches!(house.stage.session.playback(), Playback::Playing(_)));
    let library = house.stage.session.library().unwrap();
    assert_eq!((library.last_opened, library.entries[0].id), (Some(there), there), "but it was opened last");
}

#[test]
fn a_command_of_the_page_is_one_that_is_answered() {
    let page = include_str!("../../../src/phone/backend.ts");
    let folder = Folder::new("phones-commands");
    let house = house(&folder);
    house.phones.turn(true).unwrap();
    let phone = house.phone();
    let mut commands: Vec<&str> =
        page.split("ask<").skip(1).filter_map(|rest| rest.split('"').nth(1)).collect();
    commands.sort_unstable();
    commands.dedup();
    assert!(commands.len() > 10, "{commands:?}");
    for command in commands {
        let status = phone.ask(command, json!({"id": 99, "piece": "", "title": ""})).status;
        assert!(status != 404, "{command}: {status}");
    }
}
