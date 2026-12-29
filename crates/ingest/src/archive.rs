//! The ZIP archive that an e-book or a Word file is.
//!
//! Entries are read into memory one at a time when they are asked for, never written to
//! disk, and never beyond [`ARCHIVE_UNPACKED_BYTES`] for the whole archive: a small file can
//! claim to hold terabytes.

use std::cell::Cell;
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;

use zip::ZipArchive;
use zip::result::ZipError;

use crate::limits::{ARCHIVE_DIRECTORY_BYTES, ARCHIVE_ENTRIES, ARCHIVE_UNPACKED_BYTES};
use crate::{IngestError, decode};

#[derive(Debug)]
pub struct Archive {
    zip: ZipArchive<Metered>,
    /// The entries by name in small letters: files made on Windows mix them up.
    names: HashMap<String, usize>,
    /// How much may still be unpacked.
    left: u64,
}

impl Archive {
    pub fn open(bytes: Vec<u8>) -> Result<Self, IngestError> {
        Self::open_within(bytes, ARCHIVE_UNPACKED_BYTES)
    }

    fn open_within(bytes: Vec<u8>, left: u64) -> Result<Self, IngestError> {
        let allowance = Rc::new(Cell::new(ARCHIVE_DIRECTORY_BYTES));
        let source = Metered { inner: Cursor::new(bytes), allowance: Rc::clone(&allowance) };
        let zip = ZipArchive::new(source)
            .map_err(|error| IngestError::Damaged(format!("the archive's list of entries: {error}")))?;
        if zip.len() > ARCHIVE_ENTRIES {
            return Err(IngestError::TooLarge(format!("an archive of {} entries", zip.len())));
        }
        // From here on what is unpacked is counted, not what is read.
        allowance.set(u64::MAX);
        let mut names = HashMap::new();
        for index in 0..zip.len() {
            if let Some(Ok(name)) = zip.name_for_index(index) {
                names.entry(name.to_lowercase()).or_insert(index);
            }
        }
        Ok(Self { zip, names, left })
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains_key(&name.to_lowercase())
    }

    /// The names of all entries, in small letters.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.keys().map(String::as_str)
    }

    /// The content of an entry, or `None` when there is none of that name.
    pub fn bytes(&mut self, name: &str) -> Result<Option<Vec<u8>>, IngestError> {
        let Some(index) =
            self.zip.index_for_name(name).or_else(|| self.names.get(&name.to_lowercase()).copied())
        else {
            return Ok(None);
        };
        let entry = self.zip.by_index(index).map_err(|error| match error {
            ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) | ZipError::InvalidPassword => {
                IngestError::Protected(format!("{name} asks for a password"))
            }
            other => IngestError::Damaged(format!("{name}: {other}")),
        })?;
        let mut bytes = Vec::new();
        entry
            .take(self.left + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| IngestError::Damaged(format!("{name}: {error}")))?;
        let read = bytes.len() as u64;
        if read > self.left {
            return Err(IngestError::TooLarge(format!(
                "{name} and what was read before it unpack to too much"
            )));
        }
        self.left -= read;
        Ok(Some(bytes))
    }

    /// The content of an entry as text, or `None` when there is none or it is not text.
    pub fn text(&mut self, name: &str) -> Result<Option<String>, IngestError> {
        let bytes = self.bytes(name)?;
        Ok(bytes.and_then(|bytes| decode::text(&bytes, decode::declared(&bytes).as_deref())))
    }
}

/// The archive's bytes, of which only so many may be read while the list of entries is:
/// the list is kept in memory, and a large file can be all list.
#[derive(Debug)]
struct Metered {
    inner: Cursor<Vec<u8>>,
    allowance: Rc<Cell<u64>>,
}

impl Read for Metered {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        let left = self.allowance.get().checked_sub(read as u64);
        self.allowance.set(left.ok_or_else(|| std::io::Error::other("the list of entries is too long"))?);
        Ok(read)
    }
}

impl Seek for Metered {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in entries {
            writer.start_file(*name, SimpleFileOptions::default()).expect("a new entry");
            writer.write_all(content).expect("in memory");
        }
        writer.finish().expect("in memory").into_inner()
    }

    #[test]
    fn entries_are_found_also_when_the_capitals_differ() {
        let mut archive = Archive::open(zipped(&[("OEBPS/One.xhtml", b"one")])).expect("a good archive");
        assert_eq!(archive.bytes("OEBPS/One.xhtml").expect("there"), Some(b"one".to_vec()));
        assert_eq!(archive.text("oebps/one.XHTML").expect("there").as_deref(), Some("one"));
        assert_eq!(archive.bytes("two").expect("no error"), None);
    }

    #[test]
    fn an_archive_that_unpacks_to_too_much_is_refused() {
        let zeros = vec![b'a'; 100_000];
        let bytes = zipped(&[("one", &zeros), ("two", &zeros)]);
        assert!(bytes.len() < 2000, "small when packed: {}", bytes.len());
        let mut archive = Archive::open_within(bytes, 150_000).expect("the list is fine");
        assert!(archive.bytes("one").is_ok());
        assert!(
            matches!(archive.bytes("two"), Err(IngestError::TooLarge(_))),
            "the bound is for all together"
        );
    }

    #[test]
    fn an_archive_of_too_many_entries_is_refused() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for number in 0..=ARCHIVE_ENTRIES {
            writer.start_file(number.to_string(), SimpleFileOptions::default()).expect("a new entry");
        }
        let bytes = writer.finish().expect("in memory").into_inner();
        assert!(matches!(Archive::open(bytes), Err(IngestError::TooLarge(_))));
    }

    #[test]
    fn a_cut_off_archive_is_damaged() {
        let whole = zipped(&[("one", b"one")]);
        assert!(matches!(Archive::open(whole[..whole.len() / 2].to_vec()), Err(IngestError::Damaged(_))));
    }
}
