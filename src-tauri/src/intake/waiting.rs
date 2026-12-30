//! Files that wait to be read in. A person can drop twenty scanned books at once, and phones
//! can send some too: held in memory they would take gigabytes until their turn comes.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// Smaller ones are not worth a file.
const SMALL_BYTES: usize = 1024 * 1024;
/// Whatever is older was left behind by an app that was cut off. Another copy of the app may be
/// open, and what waits for that one is not that old.
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 60 * 60);

pub struct WaitingRoom {
    folder: PathBuf,
    /// How many files there have been.
    files: AtomicU64,
}

/// A file's bytes until they are wanted. On disk they are removed with this.
pub enum Waiting {
    Memory(Vec<u8>),
    Disk(OnDisk),
}

pub struct OnDisk(PathBuf);

impl WaitingRoom {
    pub fn open(folder: PathBuf) -> Self {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let changed = entry.metadata().and_then(|about| about.modified());
            let age = changed.ok().and_then(|changed| SystemTime::now().duration_since(changed).ok());
            if age.is_some_and(|age| age > LEFT_BEHIND) {
                // One that cannot be removed is tried again at the next start.
                let _ = fs::remove_file(entry.path());
            }
        }
        Self { folder, files: AtomicU64::new(0) }
    }

    /// Puts a large file on disk. Where that does not work it waits in memory.
    pub fn keep(&self, bytes: Vec<u8>) -> Waiting {
        if bytes.len() <= SMALL_BYTES {
            return Waiting::Memory(bytes);
        }
        let number = self.files.fetch_add(1, Ordering::Relaxed);
        // Made first, so that one that is written only in part is removed too.
        let file = OnDisk(self.folder.join(format!("{}-{number}", std::process::id())));
        let written = fs::create_dir_all(&self.folder).and_then(|()| fs::write(&file.0, &bytes));
        if written.is_ok() { Waiting::Disk(file) } else { Waiting::Memory(bytes) }
    }
}

impl Waiting {
    pub fn take(self) -> io::Result<Vec<u8>> {
        match self {
            Self::Memory(bytes) => Ok(bytes),
            Self::Disk(file) => fs::read(&file.0),
        }
    }
}

impl Drop for OnDisk {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use std::fs::File;

    #[test]
    fn a_large_file_waits_on_disk_and_leaves_nothing_there() {
        let folder = Folder::new("waiting");
        let path = folder.path().join("waiting");
        let count = || fs::read_dir(&path).map_or(0, Iterator::count);
        let room = WaitingRoom::open(path.clone());
        let large = |byte| vec![byte; SMALL_BYTES + 1];
        let (first, second, small) = (room.keep(large(1)), room.keep(large(2)), room.keep(vec![3]));
        assert_eq!(count(), 2);
        assert_eq!(first.take().unwrap(), large(1));
        assert_eq!(count(), 1, "it is read once");
        drop(second);
        assert_eq!(count(), 0, "nor does one stay that nobody wanted");
        assert_eq!(small.take().unwrap(), [3]);
    }

    #[test]
    fn without_a_place_on_disk_it_waits_in_memory() {
        let folder = Folder::new("waiting-nowhere");
        let path = folder.path().join("a-file");
        fs::write(&path, "x").unwrap();
        let waiting = WaitingRoom::open(path).keep(vec![7; SMALL_BYTES + 1]);
        assert!(matches!(waiting, Waiting::Memory(_)));
    }

    #[test]
    fn what_was_left_behind_is_cleared_away_and_what_another_copy_has_is_not() {
        let folder = Folder::new("waiting-old");
        for name in ["old", "new"] {
            fs::write(folder.path().join(name), "x").unwrap();
        }
        let old = File::options().append(true).open(folder.path().join("old")).unwrap();
        old.set_modified(SystemTime::now() - 2 * LEFT_BEHIND).unwrap();
        WaitingRoom::open(folder.path().to_path_buf());
        let left: Vec<_> = fs::read_dir(folder.path()).unwrap().map(|one| one.unwrap().file_name()).collect();
        assert_eq!(left, ["new"]);
    }
}
