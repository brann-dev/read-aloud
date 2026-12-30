//! What a player shows of a file: an ID3 tag at its start.
//!
//! Version 2.3 and not the newer 2.4, which some players do not read, nor did Windows' own file
//! manager for long; what reads 2.4 reads 2.3. Written here and not by LAME, whose Rust wrapper
//! knows neither the number of a track nor letters outside Latin-1.

use crate::names::line;

/// The genre that players know books by. Articles have it too: it is read to somebody.
const GENRE: &str = "Audiobook";
/// Who made it, when nobody is named as the author.
const NO_AUTHOR: &str = "Read Aloud";

pub struct Tag<'a> {
    pub title: &'a str,
    /// The document's title. Players put the files of one album together.
    pub album: &'a str,
    pub author: Option<&'a str>,
    /// Counted from 1.
    pub track: usize,
    pub tracks: usize,
}

impl Tag<'_> {
    pub fn to_bytes(&self) -> Vec<u8> {
        let author = self.author.map(line).filter(|author| !author.is_empty());
        let mut frames = Vec::new();
        text_frame(&mut frames, *b"TIT2", &line(self.title));
        text_frame(&mut frames, *b"TPE1", author.as_deref().unwrap_or(NO_AUTHOR));
        text_frame(&mut frames, *b"TALB", &line(self.album));
        text_frame(&mut frames, *b"TRCK", &format!("{}/{}", self.track, self.tracks));
        text_frame(&mut frames, *b"TCON", GENRE);

        let mut tag = b"ID3\x03\0\0".to_vec();
        // The length is in four bytes of seven bits each, so that no player takes it for sound.
        // Five lines of at most 250 letters are far from the most that can be said so.
        let length = frames.len();
        tag.extend([21, 14, 7, 0].map(|shift| (length >> shift & 0x7f) as u8));
        tag.extend(frames);
        tag
    }
}

/// Letters outside ASCII are written as UTF-16. The standard would allow Latin-1 for some of
/// them, but there are players that read it as whatever their own country's letters are.
fn text_frame(frames: &mut Vec<u8>, name: [u8; 4], text: &str) {
    let content: Vec<u8> = if text.is_ascii() {
        [0].into_iter().chain(text.bytes()).collect()
    } else {
        let units = std::iter::once(0xfeff).chain(text.encode_utf16());
        [1].into_iter().chain(units.flat_map(u16::to_le_bytes)).collect()
    };
    frames.extend(name);
    frames.extend((content.len() as u32).to_be_bytes());
    frames.extend([0, 0]);
    frames.extend(content);
}
