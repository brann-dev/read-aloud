//! How large the parts of a PDF unpack to, looked at before anything unpacks them whole.
//!
//! The PDF reader takes the memory that a stream asks for, and a stream can ask for a
//! thousand times its own size, or a million when it is packed twice. So every stream is
//! unpacked here first, to nowhere, and counted.
//!
//! What this cannot see: a stream packed by LZW or run lengths is judged by its packed size
//! only, and one that says it is a picture is let through, since pictures are not unpacked.

use std::io::Read;

use flate2::read::{DeflateDecoder, ZlibDecoder};
use hayro_interpret::hayro_syntax::Filter;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{Name, Object};

use crate::IngestError;
use crate::limits::{PDF_STREAM_BYTES, PDF_UNPACKED_BYTES, PDF_UNTOLD_STREAM_BYTES};

/// Looks through the bytes of the file, as it must before the file is opened: opening it
/// unpacks the lists of what is in it.
pub fn check_packed(bytes: &[u8]) -> Result<(), IngestError> {
    check_packed_within(bytes, PDF_UNPACKED_BYTES)
}

fn check_packed_within(bytes: &[u8], mut left: u64) -> Result<(), IngestError> {
    let mut at = 0;
    while let Some(found) = find(&bytes[at..], b"stream") {
        let start = at + found;
        at = start + 6;
        let begins = match &bytes[at..] {
            [b'\r', b'\n', ..] => at + 2,
            [b'\n' | b'\r', ..] => at + 1,
            _ => continue,
        };
        if !bytes[..start].ends_with(b"end") {
            check(&bytes[begins..], &mut left)?;
        }
    }
    Ok(())
}

/// Looks at the streams once more when the file is open: only now can those of an encrypted
/// file be read, and only now is it certain how each is packed.
pub fn check_loaded(pdf: &Pdf) -> Result<(), IngestError> {
    let is_encrypted = find(pdf.data().as_ref(), b"/Encrypt").is_some();
    let mut left = PDF_UNPACKED_BYTES;
    for object in pdf.objects() {
        let Object::Stream(stream) = object else { continue };
        let filters = stream.filters();
        let is_picture = stream.dict().get::<Name<'_>>("Subtype").is_some_and(|kind| &*kind == b"Image");
        let untold =
            filters.iter().any(|filter| matches!(filter, Filter::LzwDecode | Filter::RunLengthDecode));
        if untold && !is_picture && stream.raw_data().len() > PDF_UNTOLD_STREAM_BYTES {
            return Err(too_large());
        }
        if is_encrypted && filters.first() == Some(&Filter::FlateDecode) {
            check(&stream.raw_data(), &mut left)?;
        }
    }
    Ok(())
}

/// Counts what a stream unpacks to; `left` is what all streams together may still have.
fn check(packed: &[u8], left: &mut u64) -> Result<(), IngestError> {
    const MOST_LAYERS: usize = 4;
    for layers in 1..=MOST_LAYERS {
        let mut unpacked: Box<dyn Read + '_> = Box::new(packed);
        for layer in 0..layers {
            // The first two bytes say which of two wrappings it has; inside, only one is known.
            let is_bare = layer == 0 && !begins_as_zlib(packed);
            unpacked = if is_bare {
                Box::new(DeflateDecoder::new(unpacked))
            } else {
                Box::new(ZlibDecoder::new(unpacked))
            };
        }
        let (size, start) = measure(unpacked, PDF_STREAM_BYTES.min(*left));
        *left = left.checked_sub(size).filter(|_| size <= PDF_STREAM_BYTES).ok_or_else(too_large)?;
        if !begins_as_zlib(&start) {
            return Ok(());
        }
    }
    Err(too_large())
}

/// Reads to the end, to an error or past the limit, and gives how much there was and the
/// first two bytes.
fn measure(mut from: impl Read, limit: u64) -> (u64, [u8; 2]) {
    let mut buffer = vec![0; 64 * 1024];
    let mut start = [0; 2];
    let mut size = 0;
    while size <= limit {
        match from.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                if size == 0 && read > 1 {
                    start.copy_from_slice(&buffer[..2]);
                }
                size += read as u64;
            }
        }
    }
    (size, start)
}

fn begins_as_zlib(bytes: &[u8]) -> bool {
    matches!(bytes, [first, second, ..] if first & 0x0f == 8 && first >> 4 < 8 && (u16::from(*first) << 8 | u16::from(*second)) % 31 == 0)
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).position(|window| window == what)
}

fn too_large() -> IngestError {
    IngestError::TooLarge("a part of the PDF unpacks to too much".to_string())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use super::*;

    fn packed(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(bytes).expect("in memory");
        encoder.finish().expect("in memory")
    }

    #[test]
    fn a_stream_is_measured_through_all_its_layers() {
        let zeros = packed(&vec![0; 1_000_000]);
        let twice = packed(&zeros);
        let mut left = 1_500_000;
        assert!(check(&zeros, &mut left).is_ok());
        assert_eq!(left, 500_000);
        assert!(check(&zeros, &mut left).is_err(), "together they are too much");
        assert!(check(&twice, &mut 900_000).is_err(), "what is inside counts");
        assert!(check(b"BT (text) Tj ET", &mut 100).is_ok(), "not packed at all");
    }

    #[test]
    fn every_stream_in_the_file_is_found() {
        let one =
            [b"1 0 obj <<>> stream\r\n".as_slice(), &packed(&[0; 1000]), b"\nendstream endobj\n"].concat();
        let two = one.repeat(2);
        assert!(check_packed_within(&two, 2000).is_ok());
        assert!(check_packed_within(&two, 1999).is_err());
        assert!(check_packed(b"stream").is_ok());
        assert!(check_packed(b"endstream\nstream\n").is_ok());
    }
}
