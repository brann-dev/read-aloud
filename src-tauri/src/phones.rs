//! Listening on a phone in the same house: a small web server that shows the phone the app's
//! own screens, and gives it the library and the sound.
//!
//! It is off until a person turns it on. The house is taken for an unfriendly place: who gets
//! an answer is decided in `door`, a phone is let in with a `code` from this computer's screen,
//! and `serve` has the bounds. What a phone plays is its own affair: this computer's reading
//! and the phone's never touch, and meet only in the place that the library keeps.

mod answers;
mod code;
mod commands;
mod door;
mod home;
mod linger;
mod news;
pub(crate) mod pieces;
mod remembered;
mod secret;
mod serve;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::channel::Channel;
use readaloud_library::DocumentId;
use tokio::sync::Semaphore;

use crate::contract::{self, Event, Listening, PhoneKind, Problem, Tell};
use crate::lock;
use crate::opened::Opened;
use crate::session::Session;
use crate::settings::SaveError;
use code::Code;
use news::{News, message};
use pieces::Pieces;
pub use remembered::PhoneId;
use remembered::Remembered;
use serve::Server;

/// The door phones knock at, unless something else has it. It is below those that systems hand
/// out by themselves, and nobody's by name.
pub const PORT: u16 = 14350;
/// So many behind it are tried before any other.
const MORE_PORTS: u16 = 20;
/// How often it looks whether the code is still good, and whether the computer has another
/// address by now.
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// Documents kept cut into sentences: a phone tells of every sentence it has come to.
const TEXTS: usize = 3;

/// One of the app's files, as the window gets it too.
pub struct Screen {
    pub bytes: Vec<u8>,
    /// For example `text/css`.
    pub kind: String,
}

/// Finds a file of the app's screens by its name in the build.
pub type Screens = Box<dyn Fn(&str) -> Option<Screen> + Send + Sync>;

#[derive(Debug, Clone)]
pub struct Places {
    /// The file with the phones that may come in.
    pub remembered: PathBuf,
    /// The address to listen at. Where that is this computer's own (127.0.0.1) nobody else is
    /// listened to: for trying it out.
    pub listen: IpAddr,
    /// [`PORT`], or 0 for any that is free.
    pub port: u16,
}

/// Listening on phones, on or off.
pub struct Phones {
    inner: Arc<Inner>,
    /// While it is on. Held for as long as it takes to turn it on or off.
    server: Mutex<Option<Server>>,
}

/// What the server's threads share. It does not have the server, which ends with [`Phones`].
struct Inner {
    session: Arc<Session>,
    screens: Screens,
    tell: Tell,
    places: Places,
    pieces: Pieces,
    news: News,
    remembered: Mutex<Remembered>,
    code: Mutex<Option<Code>>,
    door: Mutex<Door>,
    /// What the window was told last.
    told: Mutex<Option<contract::Phones>>,
    texts: Mutex<VecDeque<Arc<Opened>>>,
    /// The level of voice quality that the phones were told last to be in use.
    quality: Mutex<&'static str>,
    /// Who sends something large has this to themselves.
    large: Semaphore,
}

#[derive(Debug, Clone)]
enum Door {
    Closed,
    Open(SocketAddr),
    Stuck(Problem),
}

impl Phones {
    /// If it was on when the app was closed, it is on again.
    pub fn start(
        session: Arc<Session>,
        screens: Screens,
        tell: Tell,
        places: Places,
    ) -> Result<Self, Problem> {
        let (speaking, keeping, saying) = (session.clone(), session.clone(), session.clone());
        let salt = secret::random::<16>().map_err(Problem::other)?;
        let pieces = Pieces::start(
            Box::new(move || speaking.engine_now()),
            Box::new(move || keeping.kept()),
            // Another level of voice quality is another manner: a browser keeps a sound by its name, and
            // the times of one do not fit the other.
            Box::new(move |text| format!("{} {}", saying.speech_id(), saying.manner(text))),
            salt,
        );
        let remembered = Remembered::read(&places.remembered);
        let on = remembered.on;
        let quality = Mutex::new(session.quality().using);
        let inner = Arc::new(Inner {
            session,
            screens,
            tell,
            places,
            pieces,
            news: News::default(),
            remembered: Mutex::new(remembered),
            code: Mutex::new(None),
            door: Mutex::new(Door::Closed),
            told: Mutex::new(None),
            texts: Mutex::new(VecDeque::new()),
            quality,
            large: Semaphore::new(1),
        });
        let phones = Self { inner, server: Mutex::new(None) };
        if on {
            phones.open_door(&mut lock(&phones.server));
        }
        Ok(phones)
    }

    pub fn state(&self) -> contract::Phones {
        self.inner.state()
    }

    /// Turns it on, with a code on the screen to let a phone in, or off. Which of them it is
    /// holds for the next start too. Off, nobody is listened to; the phones are not forgotten.
    pub fn turn(&self, on: bool) -> Result<(), Problem> {
        let mut server = lock(&self.server);
        if on {
            if server.is_none() {
                self.open_door(&mut server);
            }
            if server.is_some() {
                self.inner.new_code()?;
            }
        } else {
            drop(server.take());
            *lock(&self.inner.door) = Door::Closed;
            *lock(&self.inner.code) = None;
            self.inner.news.leave_all();
            self.inner.pieces.leave_all();
        }
        let saved = self.inner.remember(|remembered| remembered.on = on);
        self.inner.tell_if_changed();
        saved.map_err(Problem::other)
    }

    fn open_door(&self, server: &mut Option<Server>) {
        let first = self.inner.places.port;
        let kept = lock(&self.inner.remembered).port;
        let others = if first == 0 { first..=first } else { first..=first.saturating_add(MORE_PORTS) };
        let ports = kept.into_iter().chain(others).chain([0]);
        *lock(&self.inner.door) = match Server::start(self.inner.places.listen, ports, self.inner.clone()) {
            Ok(started) => {
                let address = started.address;
                *server = Some(started);
                if kept.is_none() {
                    // If that cannot be written down, the next start only has to look again.
                    let _ = self.inner.remember(|remembered| remembered.port = Some(address.port()));
                }
                Door::Open(address)
            }
            Err(error) => Door::Stuck(Problem::other(error)),
        };
    }

    /// Another code in place of the last one.
    pub fn new_code(&self) -> Result<(), Problem> {
        // Not while it is being turned off, which takes the code away.
        let server = lock(&self.server);
        if server.is_none() {
            return Err(Problem::other("no phone is listened to"));
        }
        self.inner.new_code()?;
        self.inner.tell_if_changed();
        Ok(())
    }

    /// The phone cannot come in any more, and what it was in the middle of ends.
    pub fn forget(&self, phone: PhoneId) -> Result<(), Problem> {
        let saved = self.inner.remember(|remembered| remembered.forget(phone));
        self.inner.news.leave(phone);
        self.inner.pieces.leave(phone);
        self.inner.tell_if_changed();
        saved.map_err(Problem::other)
    }

    /// Passes on to the phones what they should know of too.
    pub fn hear(&self, event: &Event) {
        self.inner.pass_on(event, None);
    }

    /// To be called when the app closes.
    pub fn close(&self) {
        drop(lock(&self.server).take());
    }
}

/// Looks again now and then for what changes without anybody's doing.
async fn look_after(inner: Arc<Inner>) {
    loop {
        tokio::time::sleep(LOOK_EVERY).await;
        inner.tell_if_changed();
    }
}

impl Inner {
    fn state(&self) -> contract::Phones {
        let paired = lock(&self.remembered).list();
        let door = lock(&self.door).clone();
        let listening = match door {
            Door::Closed => Listening::Off,
            Door::Stuck(problem) => Listening::Failed { problem },
            Door::Open(door) => {
                let listens_to_itself = door.ip().is_loopback();
                let own =
                    if listens_to_itself { Some(door.ip()) } else { home::own_address().map(IpAddr::V4) };
                let address = own.map(|own| format!("http://{}", SocketAddr::new(own, door.port())));
                let code = lock(&self.code);
                let code = code.as_ref().filter(|code| code.is_good(Instant::now()));
                let picture =
                    code.zip(address.as_ref()).and_then(|(code, address)| code.picture(address).ok());
                Listening::On { address, code: picture }
            }
        };
        contract::Phones { listening, paired }
    }

    /// Locked while it tells, so that the window never hears of an older state after a newer.
    fn tell_if_changed(&self) {
        let mut told = lock(&self.told);
        let now = self.state();
        if told.as_ref() != Some(&now) {
            (self.tell)(Event::Phones(now.clone()));
            *told = Some(now);
        }
    }

    fn remember(&self, change: impl FnOnce(&mut Remembered)) -> Result<(), SaveError> {
        let mut remembered = lock(&self.remembered);
        change(&mut remembered);
        remembered.save(&self.places.remembered)
    }

    fn new_code(&self) -> Result<(), Problem> {
        *lock(&self.code) = Some(Code::new(Instant::now()).map_err(Problem::other)?);
        Ok(())
    }

    /// Lets a phone in that has the code, which is used up with that. Returns the secret to
    /// give it, which it is known by from then on.
    fn pair(&self, given: &str, kind: PhoneKind) -> Option<String> {
        let now = Instant::now();
        let mut code = lock(&self.code);
        let right = code.as_mut().is_some_and(|code| code.try_with(given, now));
        *code = code.take().filter(|code| !right && code.is_good(now));
        drop(code);
        let secret = if right { secret::random::<32>().ok() } else { None };
        if let Some(secret) = &secret {
            // If it cannot be written down, the phone is let in until the app is closed.
            let _ = self.remember(|remembered| {
                remembered.let_in(kind, now_ms(), secret);
            });
        }
        self.tell_if_changed();
        secret
    }

    fn whose(&self, secret: &str) -> Option<PhoneId> {
        lock(&self.remembered).whose(secret)
    }

    fn knows(&self, phone: PhoneId) -> bool {
        lock(&self.remembered).knows(phone)
    }

    /// What this phone is told from now on, beginning with how everything stands.
    fn listen(&self, phone: PhoneId) -> Channel<Bytes, Infallible> {
        self.news.listen(phone, || {
            let mut first = vec![message("setup", &self.session.setup())];
            first.extend(self.session.library().ok().map(|library| message("library", &library)));
            first
        })
    }

    fn pass_on(&self, event: &Event, except: Option<PhoneId>) {
        match event {
            Event::Setup(setup) => self.news.tell("setup", setup, except),
            Event::Heard(heard) => self.news.tell("heard", heard, except),
            Event::Library(library) => {
                let is_there = |id| library.entries.iter().any(|entry| entry.id == id);
                lock(&self.texts).retain(|text| is_there(text.id));
                self.news.tell("library", library, except);
            }
            // Not which they are: the list is the computer's. A phone has to ask for the names of the
            // pieces again, since those that have such a word in them have others now.
            Event::OwnWords(_) => self.news.tell("words", &(), except),
            // Of all that is said about it a phone needs only that another one speaks: all the pieces
            // have other names then.
            Event::Quality(quality) => {
                let before = std::mem::replace(&mut *lock(&self.quality), quality.using);
                if before != quality.using {
                    self.news.tell("quality", &(), except);
                }
            }
            // What this computer plays, and what its window alone shows.
            Event::Reading(_)
            | Event::Playback(_)
            | Event::Sample(_)
            | Event::SleepTimer(_)
            | Event::Phones(_)
            | Event::Savings(_)
            | Event::Updates(_) => {}
        }
    }

    /// The document as the library has it now, to be listened to from the place that it keeps.
    fn open(&self, id: DocumentId) -> Result<Arc<Opened>, Problem> {
        let opened = Arc::new(self.session.open_elsewhere(id)?);
        let mut texts = lock(&self.texts);
        texts.retain(|text| text.id != id);
        texts.push_front(opened.clone());
        texts.truncate(TEXTS);
        Ok(opened)
    }

    /// The document's text, which never changes. The place in it may be an old one.
    fn text(&self, id: DocumentId) -> Result<Arc<Opened>, Problem> {
        if let Some(text) = lock(&self.texts).iter().find(|text| text.id == id) {
            return Ok(text.clone());
        }
        let opened = Arc::new(self.session.opened(id)?);
        let mut texts = lock(&self.texts);
        texts.push_front(opened.clone());
        texts.truncate(TEXTS);
        Ok(opened)
    }
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}
