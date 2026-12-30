//! What a request is answered with.
//!
//! | | |
//! | --- | --- |
//! | `GET /`, `GET /assets/NAME` | the app's screens, to anybody in the house |
//! | `POST /pair` | the code for a cookie |
//! | `POST /api/COMMAND` | what the window's commands do, for a phone (`commands`) |
//! | `GET /events` | what the window's events tell |
//! | `GET /audio/PIECE`, `GET /audio/PIECE?first=N` | the sound of a piece, or from its sentence N on |
//! | `GET /sample/VOICE` | the recording of a voice |
//!
//! Everything under the first two needs the cookie.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::UnsyncBoxBody;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Body as _, Incoming};
use hyper::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONNECTION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_SECURITY_POLICY,
    CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, IF_RANGE, RANGE, REFERRER_POLICY, SET_COOKIE,
    X_CONTENT_TYPE_OPTIONS,
};
use hyper::http::request::Parts;
use hyper::{Method, Request, Response, StatusCode};
use serde::Deserialize;

use super::remembered::PhoneId;
use super::{Inner, commands, door};
use crate::contract::{PhoneKind, Problem, ProblemKind};

pub type Body = UnsyncBoxBody<Bytes, Infallible>;

/// The page's own files and its own connections, and nothing from anywhere else.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
    media-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// As much as a text may have (`readaloud-ingest`), written as JSON. The page knows both of these
/// (`src/phone/ask.ts`), and sends nothing larger.
const TEXT_BYTES: usize = 40 * 1024 * 1024;
const FILE_BYTES: usize = 256 * 1024 * 1024;
const SMALL_BYTES: usize = 64 * 1024;
const SMALL_WITHIN: Duration = Duration::from_secs(20);
const LARGE_WITHIN: Duration = Duration::from_secs(10 * 60);

pub async fn answer(
    request: Request<Incoming>,
    own: SocketAddr,
    inner: &Arc<Inner>,
    known: &AtomicBool,
) -> Response<Body> {
    let (request, body) = request.into_parts();
    let has_body = !body.is_end_stream();
    let mut answer = if !matches!(request.method, Method::GET | Method::HEAD | Method::POST) {
        empty(StatusCode::METHOD_NOT_ALLOWED)
    } else if door::is_from_our_page(&request, own) {
        route(&request, body, inner, known).await
    } else {
        empty(StatusCode::FORBIDDEN)
    };
    // Most of these are refused before their body has been read. Whether it was there already is
    // chance, so what follows does not depend on it: the connection ends here (`linger`).
    if has_body && answer.status().is_client_error() && answer.status() != StatusCode::UNPROCESSABLE_ENTITY {
        answer.headers_mut().insert(CONNECTION, HeaderValue::from_static("close"));
    }
    let headers = answer.headers_mut();
    for (name, value) in [
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (REFERRER_POLICY, "no-referrer"),
        (CONTENT_SECURITY_POLICY, POLICY),
        (HeaderName::from_static("cross-origin-resource-policy"), "same-origin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers.entry(CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    answer
}

async fn route(request: &Parts, body: Incoming, inner: &Arc<Inner>, known: &AtomicBool) -> Response<Body> {
    let path = request.uri.path();
    let gets = matches!(request.method, Method::GET | Method::HEAD);
    if gets && let Some(name) = screen(path) {
        return show(inner, name);
    }
    if request.method == Method::POST && path == "/pair" {
        return pair(request, body, inner).await;
    }
    let secret = door::secret(&request.headers).unwrap_or_default();
    let Some(phone) = inner.whose(secret) else { return empty(StatusCode::UNAUTHORIZED) };
    known.store(true, Ordering::Relaxed);

    let (kind, name) = path.strip_prefix('/').and_then(|path| path.split_once('/')).unwrap_or((path, ""));
    match (&request.method, kind, name) {
        (&Method::POST, "api", command) => call(request, body, inner, phone, command).await,
        (&Method::GET, "/events", "") => {
            let news = inner.listen(phone).boxed_unsync();
            let mut answer = respond(StatusCode::OK, "text/event-stream", news);
            // The page has been opened again: the cookie is good for another while.
            if let Ok(cookie) = HeaderValue::from_str(&door::cookie(secret)) {
                answer.headers_mut().insert(SET_COOKIE, cookie);
            }
            answer
        }
        (_, "audio", id) if gets => match inner.pieces.piece(phone, id).await {
            // It may have been forgotten while it waited.
            Some(made) if inner.knows(phone) => {
                let first = request.uri.query().and_then(|query| query.strip_prefix("first=")?.parse().ok());
                sound(&request.headers, made.sound_from(first.unwrap_or(0)))
            }
            Some(_) => empty(StatusCode::UNAUTHORIZED),
            None => empty(StatusCode::NOT_FOUND),
        },
        (_, "sample", voice) if gets => match inner.session.sample_file(voice) {
            Ok(file) => {
                let mut answer = sound(&request.headers, Bytes::from(file));
                // It is another one under the same name when another level of voice quality speaks.
                answer.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
                answer
            }
            Err(_) => empty(StatusCode::NOT_FOUND),
        },
        _ => empty(StatusCode::NOT_FOUND),
    }
}

/// Which of the app's files is asked for, if it can be one: the page, or a file in the one
/// folder that the build puts everything else into. No other name is even looked for.
fn screen(path: &str) -> Option<&str> {
    if path == "/" {
        return Some("index.html");
    }
    let name = path.strip_prefix("/assets/")?;
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    (!name.is_empty() && !name.starts_with('.') && name.bytes().all(is_plain)).then(|| &path[1..])
}

fn show(inner: &Inner, name: &str) -> Response<Body> {
    let is_page = name == "index.html";
    // For a file it does not have, Tauri gives the page.
    let found = (inner.screens)(name).filter(|screen| is_page || !screen.kind.starts_with("text/html"));
    let Some(screen) = found else { return empty(StatusCode::NOT_FOUND) };
    let mut answer = respond(StatusCode::OK, &screen.kind, Full::from(screen.bytes).boxed_unsync());
    // The names in the folder change with what is in them; the page has always the same one.
    let kept = if is_page { "no-cache" } else { "public, max-age=31536000, immutable" };
    answer.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static(kept));
    answer
}

#[derive(Deserialize)]
struct Pair {
    code: String,
    kind: PhoneKind,
}

async fn pair(request: &Parts, body: Incoming, inner: &Arc<Inner>) -> Response<Body> {
    let sent = match read(request, body, "application/json", SMALL_BYTES, SMALL_WITHIN).await {
        Ok(sent) => sent,
        Err(refused) => return empty(refused),
    };
    let Ok(Pair { code, kind }) = serde_json::from_slice(&sent) else {
        return empty(StatusCode::BAD_REQUEST);
    };
    let inner = inner.clone();
    let let_in = tokio::task::spawn_blocking(move || inner.pair(&code, kind)).await.ok().flatten();
    let cookie = let_in.and_then(|secret| HeaderValue::from_str(&door::cookie(&secret)).ok());
    let Some(cookie) = cookie else { return empty(StatusCode::FORBIDDEN) };
    let mut answer = empty(StatusCode::NO_CONTENT);
    answer.headers_mut().insert(SET_COOKIE, cookie);
    answer
}

async fn call(
    request: &Parts,
    body: Incoming,
    inner: &Arc<Inner>,
    phone: PhoneId,
    command: &str,
) -> Response<Body> {
    let (kind, most, within) = match command {
        "add_file" => ("application/octet-stream", FILE_BYTES, LARGE_WITHIN),
        "add_text" => ("application/json", TEXT_BYTES, LARGE_WITHIN),
        _ => ("application/json", SMALL_BYTES, SMALL_WITHIN),
    };
    // Large things one at a time: each is held in memory whole.
    let _turn = if most > SMALL_BYTES { inner.large.acquire().await.ok() } else { None };
    let sent = match read(request, body, kind, most, within).await {
        Ok(sent) => sent,
        Err(refused) => return empty(refused),
    };
    if command == "piece" {
        return match commands::piece(inner, phone, &sent).await {
            Ok(written) => json(StatusCode::OK, written),
            Err(refused) => refuse(&refused),
        };
    }
    let (inner, command, headers) = (inner.clone(), command.to_string(), request.headers.clone());
    let done =
        tokio::task::spawn_blocking(move || commands::run(&inner, phone, &command, &headers, sent)).await;
    match done {
        Ok(Some(Ok(written))) => json(StatusCode::OK, written),
        Ok(Some(Err(problem))) => refuse(&problem),
        Ok(None) => empty(StatusCode::NOT_FOUND),
        Err(error) => refuse(&Problem::other(error)),
    }
}

/// The body, if it is of the `kind` it should be, not over `most` bytes, and here in time.
async fn read(
    request: &Parts,
    body: Incoming,
    kind: &str,
    most: usize,
    within: Duration,
) -> Result<Bytes, StatusCode> {
    // A form on another page can send neither of the two kinds without asking first.
    if request.headers.get(CONTENT_TYPE).is_none_or(|sent| sent != kind) {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let stated =
        request.headers.get(CONTENT_LENGTH).and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    if stated.is_some_and(|length| length > most as u64) {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    match tokio::time::timeout(within, Limited::new(body, most).collect()).await {
        Ok(Ok(whole)) => Ok(whole.to_bytes()),
        Ok(Err(error)) if error.is::<http_body_util::LengthLimitError>() => {
            Err(StatusCode::PAYLOAD_TOO_LARGE)
        }
        Ok(Err(_)) => Err(StatusCode::BAD_REQUEST),
        Err(_) => Err(StatusCode::REQUEST_TIMEOUT),
    }
}

/// A sound, or the part of it that is asked for: an iPhone begins with the first two bytes to
/// see whether it can ask for parts, and plays nothing from a server that cannot give them.
fn sound(headers: &HeaderMap, file: Bytes) -> Response<Body> {
    let length = file.len();
    let part = headers.get(RANGE).filter(|_| !headers.contains_key(IF_RANGE));
    let (status, range, body) = match part.map_or(Part::Whole, |range| part_of(range, length)) {
        Part::Whole => (StatusCode::OK, None, file),
        Part::Some(part) => {
            let range = format!("bytes {}-{}/{length}", part.start, part.end - 1);
            (StatusCode::PARTIAL_CONTENT, Some(range), file.slice(part))
        }
        Part::None => (StatusCode::RANGE_NOT_SATISFIABLE, Some(format!("bytes */{length}")), Bytes::new()),
    };
    let mut answer = respond(status, "audio/wav", Full::from(body).boxed_unsync());
    let headers = answer.headers_mut();
    headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    // For as long as somebody listens, so that a step back is not sent again.
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("private, max-age=3600"));
    if let Some(range) = range.and_then(|range| HeaderValue::from_str(&range).ok()) {
        headers.insert(CONTENT_RANGE, range);
    }
    answer
}

#[derive(Debug, PartialEq, Eq)]
enum Part {
    Whole,
    Some(Range<usize>),
    /// It begins after the end.
    None,
}

/// What `Range` asks for of so many bytes. Several parts at once, or something else than
/// bytes, may be answered with the whole, and are.
fn part_of(range: &HeaderValue, length: usize) -> Part {
    let asked = range.to_str().ok().and_then(|range| range.strip_prefix("bytes="));
    let Some((first, last)) = asked.and_then(|asked| asked.trim().split_once('-')) else {
        return Part::Whole;
    };
    match (first.parse::<usize>(), last.parse::<usize>()) {
        (Ok(first), Ok(last)) if first > last => Part::Whole,
        (Ok(first), _) if first >= length => Part::None,
        (Ok(first), Ok(last)) => Part::Some(first..last.saturating_add(1).min(length)),
        (Ok(first), Err(_)) if last.is_empty() => Part::Some(first..length),
        // So many bytes from the end.
        (Err(_), Ok(0)) if first.is_empty() => Part::None,
        (Err(_), Ok(last)) if first.is_empty() && length > 0 => {
            Part::Some(length.saturating_sub(last)..length)
        }
        _ => Part::Whole,
    }
}

fn refuse(problem: &Problem) -> Response<Body> {
    let status = match problem.kind {
        ProblemKind::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    json(status, serde_json::to_vec(problem).unwrap_or_default())
}

fn json(status: StatusCode, written: Vec<u8>) -> Response<Body> {
    respond(status, "application/json", Full::from(written).boxed_unsync())
}

fn respond(status: StatusCode, kind: &str, body: Body) -> Response<Body> {
    let mut answer = Response::new(body);
    *answer.status_mut() = status;
    if let Ok(kind) = HeaderValue::from_str(kind) {
        answer.headers_mut().insert(CONTENT_TYPE, kind);
    }
    answer
}

fn empty(status: StatusCode) -> Response<Body> {
    let mut answer = Response::new(Full::default().boxed_unsync());
    *answer.status_mut() = status;
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_sound_is_what_was_asked_for() {
        let part = |range: &'static str| part_of(&HeaderValue::from_static(range), 1000);
        assert_eq!(part("bytes=0-1"), Part::Some(0..2), "what an iPhone begins with");
        assert_eq!(part("bytes=0-999"), Part::Some(0..1000));
        assert_eq!(part("bytes=500-"), Part::Some(500..1000), "what Chrome asks for");
        assert_eq!(part("bytes=990-5000"), Part::Some(990..1000));
        assert_eq!(part("bytes=-10"), Part::Some(990..1000));
        assert_eq!(part("bytes=-5000"), Part::Some(0..1000));
        for past in ["bytes=1000-", "bytes=1000-1001", "bytes=-0"] {
            assert_eq!(part(past), Part::None, "{past}");
        }
        for odd in ["bytes=", "bytes=-", "bytes=9-3", "bytes=a-b", "bytes=0-1,5-6", "lines=0-1", "bytes=0-1x"]
        {
            assert_eq!(part(odd), Part::Whole, "{odd}");
        }
        assert_eq!(part_of(&HeaderValue::from_static("bytes=0-1"), 0), Part::None);
    }

    #[test]
    fn the_page_knows_how_much_may_be_sent() {
        let page = include_str!("../../../src/phone/ask.ts");
        for (name, bytes) in [("LARGEST_TEXT_BYTES", TEXT_BYTES), ("LARGEST_FILE_BYTES", FILE_BYTES)] {
            let known = format!("{name} = {} * 1024 * 1024;", bytes / 1024 / 1024);
            assert!(page.contains(&known), "{known}");
        }
    }

    #[test]
    fn only_the_names_that_a_build_gives_are_looked_for() {
        assert_eq!(screen("/"), Some("index.html"));
        assert_eq!(screen("/assets/index-B3x_9.js"), Some("assets/index-B3x_9.js"));
        for path in [
            "",
            "/index.htm",
            "/assets/",
            "/assets/../secret",
            "/assets/..",
            "/assets/.hidden",
            "/assets/%2e%2e/secret",
            "/assets/a/b.js",
            "/assets/a\\b.js",
            "//assets/a.js",
            "/etc/passwd",
        ] {
            assert_eq!(screen(path), None, "{path}");
        }
    }
}
