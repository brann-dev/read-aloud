//! Downloading one file so that an interruption costs nothing.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::Asset;

/// What the caller says after each report of progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    On,
    /// Stop now. What was downloaded stays, and the next try carries on from there.
    Stop,
}

/// Why a file is not there.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("stopped before the download was finished")]
    Stopped,
    #[error("the server could not be reached ({url}): {reason}")]
    Unreachable { url: String, reason: String },
    #[error("the server answered {status} for {url}")]
    Refused { url: String, status: u16 },
    #[error("the connection ended after {got} of {expected} bytes")]
    Interrupted { got: u64, expected: u64 },
    #[error("{file} arrived damaged: its SHA-256 is not the expected one")]
    Damaged { file: String },
    #[error("there is not enough free space for {file}")]
    NoSpace { file: String },
    #[error("{path}: {source}")]
    File { path: PathBuf, source: std::io::Error },
}

impl FetchError {
    /// True when trying again can help by itself, without the person doing anything.
    pub fn is_worth_retrying(&self) -> bool {
        matches!(self, Self::Unreachable { .. } | Self::Interrupted { .. } | Self::Damaged { .. })
            || matches!(self, Self::Refused { status, .. } if *status >= 500 || *status == 429)
    }
}

/// So much stays free for everything else that is done on the computer.
const SPARE: u64 = 200_000_000;

/// Whether there is room for what is still to come. Where nobody can say that, the download finds out.
fn look_for_room(assets: &[Asset], root: &Path) -> Result<(), FetchError> {
    let Some(first) = assets.iter().find(|asset| !asset.is_present(root)) else { return Ok(()) };
    let left: u64 = assets.iter().map(|asset| asset.bytes - asset.arrived(root)).sum();
    // The folder itself may not be there yet.
    let free = root.ancestors().find_map(|folder| fs4::available_space(folder).ok());
    if free.is_some_and(|free| free < left.saturating_add(SPARE)) {
        return Err(FetchError::NoSpace { file: first.file.clone() });
    }
    Ok(())
}

/// Downloads every asset that is not in place under `root`, one after another.
/// `progress` is told the bytes that are there and the bytes of all the assets together.
/// Each file is tried up to `tries` times when trying again can help.
/// Nothing is begun where there is no room for all of it.
pub fn fetch_all(
    assets: &[Asset],
    root: &Path,
    tries: u32,
    progress: &mut dyn FnMut(u64, u64) -> Go,
) -> Result<(), FetchError> {
    look_for_room(assets, root)?;
    let total: u64 = assets.iter().map(|asset| asset.bytes).sum();
    let mut before = 0;
    for asset in assets {
        let mut attempt = 1;
        loop {
            let result = fetch(asset, root, &mut |done, _| progress(before + done, total));
            match result {
                Ok(()) => break,
                Err(error) if error.is_worth_retrying() && attempt < tries => {
                    std::thread::sleep(Duration::from_millis(400 * u64::from(attempt)));
                    attempt += 1;
                }
                Err(error) => return Err(error),
            }
        }
        before += asset.bytes;
    }
    Ok(())
}

/// Downloads one asset to its place under `root`, unless it is there already.
///
/// The bytes go into `NAME.part`; a part that is already there is carried on from. Only
/// a complete file with the right SHA-256 is given its real name. `progress` is told the
/// bytes that are there and the bytes of the whole file.
pub fn fetch(asset: &Asset, root: &Path, progress: &mut dyn FnMut(u64, u64) -> Go) -> Result<(), FetchError> {
    if asset.is_present(root) {
        progress(asset.bytes, asset.bytes);
        return Ok(());
    }
    let place = asset.path(root);
    let part = part_path(&place);
    let file_error = |path: &Path| {
        let (path, file) = (path.to_path_buf(), asset.file.clone());
        move |source: std::io::Error| match source.kind() {
            std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
                FetchError::NoSpace { file }
            }
            _ => FetchError::File { path, source },
        }
    };
    if let Some(folder) = place.parent() {
        std::fs::create_dir_all(folder).map_err(file_error(folder))?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&part)
        .map_err(file_error(&part))?;
    let mut have = file.metadata().map_err(file_error(&part))?.len();
    if have > asset.bytes {
        file.set_len(0).map_err(file_error(&part))?;
        have = 0;
    }

    let mut sha256 = Sha256::new();
    if have < asset.bytes {
        let mut response = request(&asset.url, have)?;
        if have > 0 && response.status().as_u16() == 200 {
            // The server sent the whole file again and not the rest of it.
            file.set_len(0).map_err(file_error(&part))?;
            have = 0;
        }
        hash_start(&mut file, have, &mut sha256).map_err(file_error(&part))?;
        if progress(have, asset.bytes) == Go::Stop {
            return Err(FetchError::Stopped);
        }
        let mut body = response.body_mut().as_reader();
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let read = match body.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(_) => {
                    return Err(FetchError::Interrupted { got: have, expected: asset.bytes });
                }
            };
            let room = usize::try_from(asset.bytes - have).unwrap_or(usize::MAX);
            let chunk = &buffer[..read.min(room)];
            file.write_all(chunk).map_err(file_error(&part))?;
            sha256.update(chunk);
            have += chunk.len() as u64;
            if progress(have, asset.bytes) == Go::Stop {
                file.flush().map_err(file_error(&part))?;
                return Err(FetchError::Stopped);
            }
            if have == asset.bytes {
                break;
            }
        }
        file.flush().map_err(file_error(&part))?;
        if have < asset.bytes {
            return Err(FetchError::Interrupted { got: have, expected: asset.bytes });
        }
    } else {
        hash_start(&mut file, have, &mut sha256).map_err(file_error(&part))?;
    }

    if hex(&sha256.finalize()) != asset.sha256 {
        drop(file);
        std::fs::remove_file(&part).map_err(file_error(&part))?;
        return Err(FetchError::Damaged { file: asset.file.clone() });
    }
    file.sync_all().map_err(file_error(&part))?;
    drop(file);
    std::fs::rename(&part, &place).map_err(file_error(&place))?;
    Ok(())
}

pub(super) fn part_path(place: &Path) -> PathBuf {
    let mut name = place.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    place.with_file_name(name)
}

/// Of a whole file, as an [`Asset`] has it.
pub(super) fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut sha256 = Sha256::new();
    let bytes = file.metadata()?.len();
    hash_start(&mut file, bytes, &mut sha256)?;
    Ok(hex(&sha256.finalize()))
}

/// Feeds the first `have` bytes of the part to the hash and leaves the file at its end.
fn hash_start(file: &mut File, have: u64, sha256: &mut Sha256) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let mut left = have;
    let mut buffer = vec![0_u8; 64 * 1024];
    while left > 0 {
        let want = usize::try_from(left).unwrap_or(usize::MAX).min(buffer.len());
        file.read_exact(&mut buffer[..want])?;
        sha256.update(&buffer[..want]);
        left -= want as u64;
    }
    file.seek(SeekFrom::Start(have))?;
    Ok(())
}

fn request(url: &str, from: u64) -> Result<ureq::http::Response<ureq::Body>, FetchError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .user_agent(concat!("read-aloud/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut asked = agent.get(url);
    if from > 0 {
        asked = asked.header("Range", format!("bytes={from}-"));
    }
    let response = asked
        .call()
        .map_err(|error| FetchError::Unreachable { url: url.to_string(), reason: error.to_string() })?;
    match response.status().as_u16() {
        200 | 206 => Ok(response),
        status => Err(FetchError::Refused { url: url.to_string(), status }),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// How the test server misbehaves.
    #[derive(Clone, Copy, PartialEq)]
    enum Server {
        Good,
        /// Ends the first connection after this many bytes of the body.
        CutsFirstAnswerAfter(usize),
        /// Sends the whole file whatever range is asked for.
        IgnoresRanges,
        Gone,
    }

    struct Fixture {
        root: PathBuf,
        asset: Asset,
        requests: Arc<AtomicUsize>,
        ranges: Arc<Mutex<Vec<Option<u64>>>>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn content() -> Vec<u8> {
        (0..300_000_u32).flat_map(|n| n.to_le_bytes()).collect()
    }

    fn serve(name: &str, behaviour: Server, sent: Vec<u8>) -> Fixture {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on this computer");
        let port = listener.local_addr().expect("the port").port();
        let requests = Arc::new(AtomicUsize::new(0));
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let (count, seen) = (requests.clone(), ranges.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let number = count.fetch_add(1, Ordering::SeqCst);
                answer(stream, behaviour, &sent, number, &seen);
            }
        });
        let root = std::env::temp_dir().join(format!("readaloud-fetch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let good = content();
        let asset = Asset {
            file: "voices/test.bin".to_string(),
            url: format!("http://127.0.0.1:{port}/test.bin"),
            sha256: hex(&Sha256::digest(&good)),
            bytes: good.len() as u64,
        };
        Fixture { root, asset, requests, ranges }
    }

    fn answer(
        stream: TcpStream,
        behaviour: Server,
        sent: &[u8],
        number: usize,
        seen: &Mutex<Vec<Option<u64>>>,
    ) {
        let mut reader = BufReader::new(stream);
        let mut from = None;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(range) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                from = range.trim().trim_end_matches('-').parse::<u64>().ok();
            }
        }
        seen.lock().expect("the list of ranges").push(from);
        let mut stream = reader.into_inner();
        if behaviour == Server::Gone {
            let _ =
                stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        let start = match (behaviour, from) {
            (Server::IgnoresRanges, _) | (_, None) => 0,
            (_, Some(from)) => usize::try_from(from).expect("a small number").min(sent.len()),
        };
        let body = &sent[start..];
        let head = if start > 0 {
            format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                sent.len() - 1,
                sent.len(),
                body.len()
            )
        } else {
            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())
        };
        let _ = stream.write_all(head.as_bytes());
        let body = match behaviour {
            Server::CutsFirstAnswerAfter(bytes) if number == 0 => &body[..bytes.min(body.len())],
            _ => body,
        };
        let _ = stream.write_all(body);
    }

    fn quiet(_: u64, _: u64) -> Go {
        Go::On
    }

    #[test]
    fn a_whole_file_arrives_and_gets_its_name() {
        let fixture = serve("whole", Server::Good, content());
        let mut reports = Vec::new();
        fetch(&fixture.asset, &fixture.root, &mut |done, total| {
            reports.push((done, total));
            Go::On
        })
        .expect("a good server");
        assert_eq!(std::fs::read(fixture.asset.path(&fixture.root)).expect("the file"), content());
        assert!(!part_path(&fixture.asset.path(&fixture.root)).exists());
        assert_eq!(reports.last(), Some(&(fixture.asset.bytes, fixture.asset.bytes)));
        assert!(reports.windows(2).all(|pair| pair[0].0 <= pair[1].0), "progress never goes back");
    }

    #[test]
    fn a_file_that_is_there_is_not_asked_for_again() {
        let fixture = serve("there", Server::Good, content());
        fetch(&fixture.asset, &fixture.root, &mut quiet).expect("a good server");
        fetch(&fixture.asset, &fixture.root, &mut quiet).expect("nothing to do");
        assert_eq!(fixture.requests.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_cut_connection_is_carried_on_from_where_it_stopped() {
        let fixture = serve("cut", Server::CutsFirstAnswerAfter(500_000), content());
        match fetch(&fixture.asset, &fixture.root, &mut quiet) {
            Err(FetchError::Interrupted { got, expected }) => {
                assert!(got > 0 && got <= 500_000, "{got}");
                assert_eq!(expected, fixture.asset.bytes);
            }
            other => panic!("expected Interrupted, got {other:?}"),
        }
        assert!(!fixture.asset.is_present(&fixture.root));
        fetch(&fixture.asset, &fixture.root, &mut quiet).expect("the rest of the file");
        assert_eq!(std::fs::read(fixture.asset.path(&fixture.root)).expect("the file"), content());
        let ranges = fixture.ranges.lock().expect("the list of ranges").clone();
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges[0], None);
        assert!(ranges[1].is_some_and(|from| from > 0), "the second request asks for the rest: {ranges:?}");
    }

    #[test]
    fn fetch_all_tries_again_by_itself() {
        let fixture = serve("again", Server::CutsFirstAnswerAfter(100_000), content());
        let assets = [fixture.asset.clone()];
        fetch_all(&assets, &fixture.root, 3, &mut quiet).expect("the second try finishes it");
        assert!(fixture.asset.is_present(&fixture.root));
        assert_eq!(fixture.requests.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_server_that_ignores_the_range_starts_the_file_again() {
        let fixture = serve("ignores", Server::IgnoresRanges, content());
        let place = fixture.asset.path(&fixture.root);
        std::fs::create_dir_all(place.parent().expect("a folder")).expect("the folder");
        std::fs::write(part_path(&place), &content()[..1234]).expect("a part from an earlier try");
        fetch(&fixture.asset, &fixture.root, &mut quiet).expect("the whole file again");
        assert_eq!(std::fs::read(&place).expect("the file"), content());
    }

    #[test]
    fn a_damaged_file_is_thrown_away_and_named() {
        let mut damaged = content();
        damaged[77] ^= 0xff;
        let fixture = serve("damaged", Server::Good, damaged);
        match fetch(&fixture.asset, &fixture.root, &mut quiet) {
            Err(FetchError::Damaged { file }) => assert_eq!(file, "voices/test.bin"),
            other => panic!("expected Damaged, got {other:?}"),
        }
        let place = fixture.asset.path(&fixture.root);
        assert!(!place.exists(), "a damaged file never gets the real name");
        assert!(!part_path(&place).exists(), "and its part is removed, so the next try starts clean");
    }

    #[test]
    fn stopping_keeps_what_arrived() {
        let fixture = serve("stop", Server::Good, content());
        let stopped = fetch(&fixture.asset, &fixture.root, &mut |done, _| {
            if done > 200_000 { Go::Stop } else { Go::On }
        });
        assert!(matches!(stopped, Err(FetchError::Stopped)), "{stopped:?}");
        let part = part_path(&fixture.asset.path(&fixture.root));
        let kept = std::fs::metadata(&part).expect("the part stays").len();
        assert!(kept > 200_000);
        fetch(&fixture.asset, &fixture.root, &mut quiet).expect("carried on");
        let ranges = fixture.ranges.lock().expect("the list of ranges").clone();
        assert_eq!(ranges.last().copied().flatten(), Some(kept));
    }

    #[test]
    fn a_missing_file_is_refused_and_not_tried_again() {
        let fixture = serve("gone", Server::Gone, Vec::new());
        let assets = [fixture.asset.clone()];
        match fetch_all(&assets, &fixture.root, 3, &mut quiet) {
            Err(FetchError::Refused { status, .. }) => assert_eq!(status, 404),
            other => panic!("expected Refused, got {other:?}"),
        }
        assert_eq!(fixture.requests.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn what_there_is_no_room_for_is_not_begun() {
        let fixture = serve("room", Server::Good, content());
        let endless =
            Asset { file: "voices/endless.bin".to_string(), bytes: 1 << 60, ..fixture.asset.clone() };
        let both = [fixture.asset.clone(), endless];
        let result = fetch_all(&both, &fixture.root, 1, &mut |_, _| Go::On);
        assert!(matches!(result, Err(FetchError::NoSpace { .. })), "{result:?}");
        assert_eq!(fixture.requests.load(Ordering::SeqCst), 0);
        assert!(!fixture.asset.is_present(&fixture.root));
    }

    #[test]
    fn nobody_listening_is_unreachable() {
        let asset = Asset {
            file: "x.bin".to_string(),
            url: "http://127.0.0.1:9/x.bin".to_string(),
            sha256: String::new(),
            bytes: 10,
        };
        let root = std::env::temp_dir().join(format!("readaloud-fetch-nobody-{}", std::process::id()));
        let result = fetch(&asset, &root, &mut quiet);
        let _ = std::fs::remove_dir_all(&root);
        match result {
            Err(error @ FetchError::Unreachable { .. }) => assert!(error.is_worth_retrying()),
            other => panic!("expected Unreachable, got {other:?}"),
        }
    }
}
