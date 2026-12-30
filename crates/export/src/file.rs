//! One MP3 file on its way to the disk.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::ExportError;

/// Where a file is written to. The disk, and in the tests one that is full.
pub trait Target: Write + Seek {
    /// Waits until everything is on the disk.
    fn settle(&mut self) -> std::io::Result<()>;
}

impl Target for File {
    fn settle(&mut self) -> std::io::Result<()> {
        match self.sync_all() {
            // There are places that know no such thing: some shares on a network, say.
            Err(error) if matches!(error.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput) => Ok(()),
            settled => settled,
        }
    }
}

/// Makes a new file. One of that name was left there when the app or the computer went down.
pub fn create(path: &Path) -> std::io::Result<File> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// A file that is not whole. It has a name of its own that no player looks at, and is gone when
/// this is dropped.
pub struct Unfinished<T: Target> {
    path: PathBuf,
    /// `None` when it is closed.
    file: Option<BufWriter<T>>,
}

impl<T: Target> Unfinished<T> {
    /// `path` is the name it is to have in the end.
    pub fn create(
        path: &Path,
        open: &mut dyn FnMut(&Path) -> std::io::Result<T>,
    ) -> Result<Self, ExportError> {
        let mut name = path.as_os_str().to_owned();
        name.push(".unfinished");
        let path = PathBuf::from(name);
        let file = open(&path).map_err(failed(&path))?;
        Ok(Self { path, file: Some(BufWriter::new(file)) })
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<(), ExportError> {
        self.with(|file| file.write_all(bytes))
    }

    /// Writes `bytes` over what is at `place`, and closes the file.
    pub fn complete(&mut self, place: u64, bytes: &[u8]) -> Result<(), ExportError> {
        self.with(|file| {
            file.seek(SeekFrom::Start(place))?;
            file.write_all(bytes)?;
            file.flush()?;
            file.get_mut().settle()
        })?;
        self.file = None;
        Ok(())
    }

    /// Gives it the name it is to have.
    pub fn rename(self, path: &Path) -> Result<(), ExportError> {
        std::fs::rename(&self.path, path).map_err(failed(path))
    }

    fn with(
        &mut self,
        write: impl FnOnce(&mut BufWriter<T>) -> std::io::Result<()>,
    ) -> Result<(), ExportError> {
        let written = match &mut self.file {
            Some(file) => write(file),
            None => Err(ErrorKind::BrokenPipe.into()),
        };
        written.map_err(failed(&self.path))
    }
}

impl<T: Target> Drop for Unfinished<T> {
    fn drop(&mut self) {
        // Closed first: Windows does not delete a file that is open. After `rename` there is
        // nothing of this name any more.
        self.file = None;
        let _ = std::fs::remove_file(&self.path);
    }
}

/// What an error of the disk means to the person who waits for the file.
pub fn failed(path: &Path) -> impl FnOnce(std::io::Error) -> ExportError {
    let path = path.to_path_buf();
    move |source| match source.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => ExportError::NoSpace { path },
        _ => ExportError::CannotWrite { path, source },
    }
}
