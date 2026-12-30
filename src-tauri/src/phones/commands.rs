//! What a phone's page asks for: the same commands as the window's, under the same names, as
//! far as they are about the library (the table at the end of `src/backend/types.ts`). What is
//! playing is each device's own, so in place of those that play there are three others:
//! `pieces`, `piece` and `heard`.

use bytes::Bytes;
use hyper::header::HeaderMap;
use readaloud_core::speech::Speed;
use readaloud_library::{Device, DocumentId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::Inner;
use super::remembered::PhoneId;
use crate::contract::{Event, Heard, Problem};
use crate::session::no_chapter;
use crate::upload;

#[derive(Deserialize)]
struct Nothing {}

#[derive(Deserialize)]
struct Text {
    text: String,
    title: Option<String>,
}

#[derive(Deserialize)]
struct Link {
    url: String,
}

#[derive(Deserialize)]
struct Which {
    id: DocumentId,
}

#[derive(Deserialize)]
struct Rename {
    id: DocumentId,
    title: String,
}

#[derive(Deserialize)]
struct View {
    id: DocumentId,
    chapter: Option<usize>,
}

#[derive(Deserialize)]
struct Chosen {
    /// The voices that were chosen on the phone, the last one first. None by an older page.
    #[serde(default)]
    chosen: Vec<String>,
}

#[derive(Deserialize)]
struct Pieces {
    id: DocumentId,
    voice: String,
    speed: f64,
}

#[derive(Deserialize)]
struct Piece {
    piece: String,
}

/// Runs a command on a thread that may wait. `None` when there is none of this name.
pub fn run(
    inner: &Inner,
    phone: PhoneId,
    command: &str,
    headers: &HeaderMap,
    sent: Bytes,
) -> Option<Result<Vec<u8>, Problem>> {
    let session = &inner.session;
    Some(match command {
        "setup" => with(&sent, |Nothing {}| Ok(session.setup())),
        "start_setup" => with(&sent, |Nothing {}| {
            session.start_setup();
            Ok(())
        }),
        "voices" => with(&sent, |Nothing {}| Ok(session.voices())),
        // The computer's for a phone that has not chosen its own yet.
        "voice" => with(&sent, |Chosen { chosen }| Ok(session.voice_like(&chosen))),
        "speed" => with(&sent, |Nothing {}| Ok(session.speed())),
        "library" => with(&sent, |Nothing {}| session.library()),
        "licences" => with(&sent, |Nothing {}| session.licences()),
        "add_text" => with(&sent, |Text { text, title }| session.add_text(text, title.as_deref())),
        "add_story" => with(&sent, |Nothing {}| session.add_story()),
        "add_file" => upload::name(headers)
            .and_then(|name| session.add_file(&name, sent.into()))
            .and_then(|entry| write(&entry)),
        "add_link" => with(&sent, |Link { url }| session.add_link(&url, Device::Phone)),
        "retry" => with(&sent, |Which { id }| session.retry(id, Device::Phone)),
        "rename" => with(&sent, |Rename { id, title }| session.rename(id, &title)),
        "remove" => with(&sent, |Which { id }| session.remove(id)),
        "open" => with(&sent, |Which { id }| {
            let opened = inner.open(id)?;
            opened.document(None, opened.start).ok_or_else(|| no_chapter(id))
        }),
        "view" => with(&sent, |View { id, chapter }| session.view(id, chapter)),
        "pieces" => with(&sent, |Pieces { id, voice, speed }| {
            session.known_anywhere(&voice)?;
            // It is of another set where that was changed while the phone was asking.
            let voice = session.voice_like(&[voice]);
            let speed = Speed::try_from(speed).map_err(Problem::other)?;
            Ok(inner.pieces.list(&*inner.text(id)?, &voice, speed))
        }),
        "heard" => with(&sent, |heard: Heard| {
            session.heard_elsewhere(&*inner.text(heard.id)?, heard.place)?;
            inner.pass_on(&Event::Heard(heard), Some(phone));
            Ok(())
        }),
        _ => return None,
    })
}

/// When everything in a piece is said, as soon as it has been spoken.
pub async fn piece(inner: &Inner, phone: PhoneId, sent: &[u8]) -> Result<Vec<u8>, Problem> {
    let Piece { piece } = read(sent)?;
    match inner.pieces.piece(phone, &piece).await {
        Some(made) => made.times.as_ref().map_err(Problem::clone).and_then(write),
        None => Err(Problem::other("there is no such piece")),
    }
}

fn with<A: DeserializeOwned, T: Serialize>(
    sent: &[u8],
    act: impl FnOnce(A) -> Result<T, Problem>,
) -> Result<Vec<u8>, Problem> {
    write(&act(read(sent)?)?)
}

fn read<A: DeserializeOwned>(sent: &[u8]) -> Result<A, Problem> {
    serde_json::from_slice(sent).map_err(Problem::other)
}

fn write(value: &impl Serialize) -> Result<Vec<u8>, Problem> {
    serde_json::to_vec(value).map_err(Problem::other)
}
