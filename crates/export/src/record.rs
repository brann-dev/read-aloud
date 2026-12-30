//! What the files in a folder were made from, kept in the folder: only by that can an export be
//! carried on, and files be told apart that are somebody else's.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::file::failed;
use crate::{ExportError, Reading};

const NAME: &str = ".read-aloud.json";
const VERSION: u32 = 1;
/// For whoever finds the file and wonders.
const ABOUT: &str = "Read Aloud notes here which files in this folder it made, and carries an unfinished \
                     export on by it. It can be deleted when the export is finished.";

#[derive(Serialize, Deserialize)]
struct Record {
    about: String,
    version: u32,
    files: Vec<Made>,
}

/// One file, and what it was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    pub file: String,
    /// The SHA-256 of the text.
    pub text: String,
    /// The same of what else decided how it was read. Empty when nothing did, and in the records
    /// of versions that knew of nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub manner: String,
    #[serde(flatten)]
    pub reading: Reading,
    /// How long it is.
    pub samples: u64,
}

/// What stands for a text in the record.
pub fn fingerprint(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

/// What stands there for a manner.
pub fn manner(manner: &str) -> String {
    if manner.is_empty() { String::new() } else { fingerprint(manner) }
}

/// The files in `folder` that are recorded and still there. `None` when there is no record, and
/// also when it cannot be understood: nothing is known to be ours then, and nothing is touched.
pub fn read(folder: &Path) -> Result<Option<Vec<Made>>, ExportError> {
    let path = folder.join(NAME);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(&path)(error)),
    };
    let known = serde_json::from_slice(&bytes).ok().filter(|record: &Record| record.version == VERSION);
    Ok(known.map(|mut record| {
        record.files.retain(|made| is_plain(&made.file) && folder.join(&made.file).is_file());
        record.files
    }))
}

/// Written beside the old one and put in its place, so that there is always a whole one.
pub fn write(folder: &Path, files: Vec<Made>) -> Result<(), ExportError> {
    let path = folder.join(NAME);
    let next = folder.join(format!("{NAME}.new"));
    let record = Record { about: ABOUT.to_string(), version: VERSION, files };
    let written = serde_json::to_vec_pretty(&record).map_err(std::io::Error::from).and_then(|json| {
        let mut options = OpenOptions::new();
        hide(options.write(true).create(true).truncate(true));
        let mut file = options.open(&next)?;
        file.write_all(&json)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&next, &path)
    });
    written.map_err(|error| {
        let _ = std::fs::remove_file(&next);
        failed(&path)(error)
    })
}

/// Takes away the record of a folder in which nothing was finished, and the folder with it if
/// that leaves it empty.
pub fn remove_with_folder(folder: &Path) {
    let _ = std::fs::remove_file(folder.join(NAME));
    let _ = std::fs::remove_dir(folder);
}

/// A folder can come from anywhere with its record, and files are deleted by what that says. So
/// it can only name files beside itself, of the kind that is written here.
fn is_plain(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let only = match (parts.next(), parts.next()) {
        (Some(Component::Normal(part)), None) => PathBuf::from(part),
        _ => return false,
    };
    only.as_os_str() == name && name.ends_with(".mp3")
}

/// On Windows a dot in front of the name does not hide a file.
#[cfg(windows)]
fn hide(options: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    options.attributes(FILE_ATTRIBUTE_HIDDEN);
}

#[cfg(not(windows))]
fn hide(_options: &mut OpenOptions) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_beside_the_record_can_be_named_in_it() {
        for name in ["01 Loomings.mp3", "..mp3", "CON.mp3"] {
            assert!(is_plain(name), "{name}");
        }
        for name in ["../a.mp3", "/a.mp3", "a/b.mp3", "./a.mp3", "a.mp3/", "..", "", "letter.odt"] {
            assert!(!is_plain(name), "{name}");
        }
    }
}
