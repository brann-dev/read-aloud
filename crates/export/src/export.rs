//! From chapters of sound to files in a folder.

use std::error::Error;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::file::{Target, Unfinished, create, failed};
use crate::lame::Encoder;
use crate::names;
use crate::record::{self, Made};
use crate::tag::Tag;
use crate::{Document, ExportError, Finished, Go, Progress, Reading, duration};

/// An export that is ready to run.
#[derive(Debug)]
pub struct Export {
    /// The folder that the files are in.
    folder: PathBuf,
    /// Whether that folder is the document's own. A single file lies in the folder that was
    /// given, among others.
    own_folder: bool,
    chapters: Vec<Planned>,
    reading: Reading,
    outdated: Vec<Made>,
}

/// A chapter as it is to be.
#[derive(Debug)]
struct Planned {
    file: String,
    tag: Vec<u8>,
    /// The fingerprint of its text, and of its manner.
    text: String,
    manner: String,
    /// How long it is, when it is there already.
    there: Option<u64>,
}

impl Export {
    /// Looks what there is of this document in `folder`, which has to exist. Writes nothing.
    pub fn prepare(document: &Document, reading: &Reading, folder: &Path) -> Result<Self, ExportError> {
        let count = document.chapters.len();
        if count == 0 {
            return Err(ExportError::NoChapters);
        }
        // Not made when it is missing: it may be on a disk that is not plugged in.
        if !std::fs::metadata(folder).map_err(failed(folder))?.is_dir() {
            return Err(failed(folder)(ErrorKind::NotADirectory.into()));
        }
        let own_folder = count > 1;
        let title = names::of_document(&document.title);
        let shown = if names::line(&document.title).is_empty() { names::UNTITLED } else { &document.title };
        let mut chapters = Vec::with_capacity(count);
        for (chapter, number) in document.chapters.iter().zip(1..) {
            let name = chapter.title.as_deref().filter(|title| !names::line(title).is_empty());
            let (file, title) = if own_folder {
                let title = name.map_or_else(|| names::chapter(number), str::to_string);
                (names::of_chapter(number, count, name), title)
            } else {
                (title.clone(), shown.to_string())
            };
            let author = document.author.as_deref();
            let tag = Tag { title: &title, album: shown, author, track: number, tracks: count };
            chapters.push(Planned {
                file: format!("{file}.mp3"),
                tag: tag.to_bytes(),
                text: record::fingerprint(&chapter.text),
                manner: record::manner(&chapter.manner),
                there: None,
            });
        }
        let folder = if own_folder { folder.join(title) } else { folder.to_path_buf() };
        let mut export =
            Self { folder, own_folder, chapters, reading: reading.clone(), outdated: Vec::new() };
        export.look()?;
        Ok(export)
    }

    /// Sorts what is there into what is kept and what is outdated, and refuses to go where
    /// something else is.
    fn look(&mut self) -> Result<(), ExportError> {
        let taken = |path: &Path| ExportError::NameTaken { path: path.to_path_buf() };
        if self.own_folder && exists(&self.folder)? && !self.folder.is_dir() {
            return Err(taken(&self.folder));
        }
        let recorded = record::read(&self.folder)?;
        if self.own_folder && recorded.is_none() && !is_empty(&self.folder)? {
            return Err(taken(&self.folder));
        }
        let mut made = recorded.unwrap_or_default();
        if !self.own_folder {
            // The others in the folder are none of this export's business.
            made.retain(|made| self.chapters.iter().any(|chapter| chapter.file == made.file));
        }
        for chapter in &self.chapters {
            let path = self.folder.join(&chapter.file);
            if !made.iter().any(|made| made.file == chapter.file) && exists(&path)? {
                return Err(taken(&path));
            }
        }
        // Two documents can have one title. They are the same one if a text is in both, however
        // much else has changed.
        let same = made.iter().any(|made| self.chapters.iter().any(|chapter| chapter.text == made.text));
        if !made.is_empty() && !same {
            return Err(taken(&self.path()));
        }
        for made in made {
            let fits = |chapter: &&mut Planned| {
                (&chapter.file, &chapter.text, &chapter.manner) == (&made.file, &made.text, &made.manner)
                    && self.reading == made.reading
            };
            match self.chapters.iter_mut().find(fits) {
                Some(chapter) => chapter.there = Some(made.samples),
                None => self.outdated.push(made),
            }
        }
        Ok(())
    }

    /// The file it will be, or the folder with the chapters.
    pub fn path(&self) -> PathBuf {
        match self.chapters.as_slice() {
            [only] => self.folder.join(&only.file),
            _ => self.folder.clone(),
        }
    }

    /// Whether each chapter is there already.
    pub fn chapters_there(&self) -> impl ExactSizeIterator<Item = bool> {
        self.chapters.iter().map(|chapter| chapter.there.is_some())
    }

    /// How the chapters sound that are there and no longer fit. Those in another voice are deleted
    /// once the first new one is ready: a person who has them so may want to be told.
    pub fn outdated(&self) -> impl ExactSizeIterator<Item = &Reading> {
        self.outdated.iter().map(|made| &made.reading)
    }

    /// Writes the chapters that are not there yet, one after another.
    ///
    /// `speak` is given the number of a chapter, counted from 0, and returns its sound in
    /// pieces: one channel at [`crate::SAMPLE_RATE`], each sample from -1 to 1. `progress` is
    /// told when a chapter begins and after every piece, and can stop the export there. However
    /// it ends, what is left is whole chapters, and a folder without any is not left.
    pub fn run<Sound, Failure>(
        self,
        speak: impl FnMut(usize) -> Sound,
        progress: &mut dyn FnMut(Progress) -> Go,
    ) -> Result<Finished, ExportError>
    where
        Sound: IntoIterator<Item = Result<Vec<f32>, Failure>>,
        Failure: Into<Box<dyn Error + Send + Sync>>,
    {
        self.run_on(&mut create, speak, progress)
    }

    /// `open` makes the files.
    pub(crate) fn run_on<T: Target, Sound, Failure>(
        mut self,
        open: &mut dyn FnMut(&Path) -> std::io::Result<T>,
        mut speak: impl FnMut(usize) -> Sound,
        progress: &mut dyn FnMut(Progress) -> Go,
    ) -> Result<Finished, ExportError>
    where
        Sound: IntoIterator<Item = Result<Vec<f32>, Failure>>,
        Failure: Into<Box<dyn Error + Send + Sync>>,
    {
        let missing: Vec<usize> =
            (0..self.chapters.len()).filter(|number| self.chapters[*number].there.is_none()).collect();
        if !missing.is_empty() {
            // A build without an encoder says so before anything is made.
            Encoder::new()?;
        }
        if self.own_folder {
            self.make_folder()?;
        }
        for number in &missing {
            let written = self.write_chapter(*number, open, speak(*number), progress);
            if let Err(error) = written {
                if self.own_folder && matches!(record::read(&self.folder), Ok(Some(made)) if made.is_empty())
                {
                    record::remove_with_folder(&self.folder);
                }
                return Err(error);
            }
        }
        // Chapters that the document no longer has.
        self.delete_outdated(|_, _| true)?;
        Ok(Finished { path: self.path(), written: missing.len(), audio: duration(self.samples_there()) })
    }

    /// With a record from the start, so that it is known as ours even if the computer goes down
    /// before a chapter is whole.
    fn make_folder(&self) -> Result<(), ExportError> {
        match std::fs::create_dir(&self.folder) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                return Err(failed(&self.folder)(error));
            }
            _ => {}
        }
        match record::read(&self.folder)? {
            Some(_) => Ok(()),
            None => record::write(&self.folder, Vec::new()).inspect_err(|_| {
                let _ = std::fs::remove_dir(&self.folder);
            }),
        }
    }

    fn write_chapter<T: Target, Failure>(
        &mut self,
        number: usize,
        open: &mut dyn FnMut(&Path) -> std::io::Result<T>,
        sound: impl IntoIterator<Item = Result<Vec<f32>, Failure>>,
        progress: &mut dyn FnMut(Progress) -> Go,
    ) -> Result<(), ExportError>
    where
        Failure: Into<Box<dyn Error + Send + Sync>>,
    {
        let before = self.samples_there();
        let chapters = self.chapters.len();
        let mut report = |samples: u64| {
            let (chapter_audio, audio) = (duration(samples), duration(before + samples));
            match progress(Progress { chapter: number, chapters, chapter_audio, audio }) {
                Go::On => Ok(()),
                Go::Stop => Err(ExportError::Stopped),
            }
        };
        report(0)?;

        let chapter = &self.chapters[number];
        let path = self.folder.join(&chapter.file);
        let mut file = Unfinished::create(&path, open)?;
        file.write(&chapter.tag)?;
        let mut encoder = Encoder::new()?;
        let mut mp3 = Vec::new();
        let mut samples = 0;
        for piece in sound {
            let piece = piece.map_err(|failure| ExportError::Speech(failure.into()))?;
            mp3.clear();
            encoder.encode(&piece, &mut mp3)?;
            file.write(&mp3)?;
            samples += piece.len() as u64;
            report(samples)?;
        }
        mp3.clear();
        let first_frame = encoder.finish(&mut mp3)?;
        file.write(&mp3)?;
        file.complete(chapter.tag.len() as u64, &first_frame)?;

        let made = Made {
            file: chapter.file.clone(),
            text: chapter.text.clone(),
            manner: chapter.manner.clone(),
            reading: self.reading.clone(),
            samples,
        };
        let is_in_the_way = made.file.clone();
        self.delete_outdated(|made, reading| made.reading != *reading || made.file == is_in_the_way)?;
        // Hours may have passed since the folder was looked at.
        if exists(&path)? {
            return Err(ExportError::NameTaken { path });
        }
        // Read again for the same reason: single files of other documents are in it too. It is
        // written before the file has its name, so that no file is ever there that it does not
        // know; one that it knows and that is not there counts for nothing.
        let mut files = record::read(&self.folder)?.unwrap_or_default();
        files.retain(|known| known.file != made.file);
        files.push(made);
        record::write(&self.folder, files)?;
        file.rename(&path)?;
        self.chapters[number].there = Some(samples);
        Ok(())
    }

    /// Those of which `goes` says so, given how the new ones sound.
    fn delete_outdated(&mut self, goes: impl Fn(&Made, &Reading) -> bool) -> Result<(), ExportError> {
        while let Some(at) = self.outdated.iter().position(|made| goes(made, &self.reading)) {
            let path = self.folder.join(&self.outdated[at].file);
            match std::fs::remove_file(&path) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(&path)(error)),
                _ => self.outdated.remove(at),
            };
        }
        Ok(())
    }

    fn samples_there(&self) -> u64 {
        self.chapters.iter().filter_map(|chapter| chapter.there).sum()
    }
}

/// Whether there is anything of this name, a link that leads nowhere included.
fn exists(path: &Path) -> Result<bool, ExportError> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(failed(path)(error)),
    }
}

/// Whether there is nothing in a folder. One that is not there has nothing in it either.
fn is_empty(folder: &Path) -> Result<bool, ExportError> {
    match std::fs::read_dir(folder) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(failed(folder)(error)),
    }
}

#[cfg(all(test, feature = "lame"))]
mod tests {
    use std::convert::Infallible;
    use std::fs::File;
    use std::io::{Seek, SeekFrom, Write};

    use super::*;
    use crate::Chapter;

    /// A disk with room for so many bytes more, on which nothing else goes wrong.
    struct Full {
        file: File,
        room: usize,
        kind: ErrorKind,
    }

    impl Write for Full {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.room == 0 {
                return Err(self.kind.into());
            }
            let written = self.file.write(&bytes[..bytes.len().min(self.room)])?;
            self.room -= written;
            Ok(written)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.file.flush()
        }
    }

    impl Seek for Full {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.file.seek(to)
        }
    }

    impl Target for Full {
        fn settle(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Exports two chapters of three seconds, of about 36,000 bytes each. The first finds room
    /// enough and the second `room` bytes. Returns the error and the names of what is left.
    fn run_out_of(room: usize, kind: ErrorKind) -> (ExportError, Vec<String>) {
        let folder = std::env::temp_dir()
            .join(format!("readaloud-export-{}-full-{room}-{kind:?}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).unwrap();
        let chapter = |text: &str| Chapter { title: None, text: text.to_string(), manner: String::new() };
        let document =
            Document { title: "B".to_string(), author: None, chapters: vec![chapter("1"), chapter("2")] };
        let reading = Reading { engine: "e".to_string(), voice: "v".to_string(), speed: "1".to_string() };
        let mut open = |path: &Path| {
            let room = if path.to_string_lossy().contains("Chapter 1") { usize::MAX } else { room };
            create(path).map(|file| Full { file, room, kind })
        };
        let export = Export::prepare(&document, &reading, &folder).unwrap();
        let speak = |_| [Ok::<_, Infallible>(vec![0.1; 72_000])];
        let error = export.run_on(&mut open, speak, &mut |_| Go::On).unwrap_err();
        let left = std::fs::read_dir(folder.join("B")).unwrap();
        let mut left: Vec<_> = left.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        std::fs::remove_dir_all(&folder).unwrap();
        (error, left)
    }

    #[test]
    fn a_full_disk_is_named_as_that_and_whole_chapters_stay() {
        // At once, in the middle, and where the last bytes are still to be put on the disk.
        for room in [0, 20_000, 36_000] {
            let (error, left) = run_out_of(room, ErrorKind::StorageFull);
            assert!(matches!(&error, ExportError::NoSpace { .. }), "with room for {room}: {error:?}");
            assert_eq!(left, [".read-aloud.json", "01 Chapter 1.mp3"], "with room for {room}");
        }
    }

    #[test]
    fn any_other_refusal_of_the_disk_is_passed_on() {
        let (error, left) = run_out_of(0, ErrorKind::PermissionDenied);
        match error {
            ExportError::CannotWrite { path, source } => {
                assert_eq!(source.kind(), ErrorKind::PermissionDenied);
                assert!(path.ends_with("B/02 Chapter 2.mp3.unfinished"), "{path:?}");
            }
            other => panic!("expected CannotWrite, got {other:?}"),
        }
        assert_eq!(left.len(), 2);
    }
}
