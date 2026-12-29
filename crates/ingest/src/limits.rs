//! How much of a document is taken on. Files come from anywhere, and one made to do harm
//! must cost no more than a large honest one. Every figure is far above what books hold.

const MIB: usize = 1024 * 1024;

/// A whole file. Scanned PDFs and illustrated e-books are large; their pictures are not read.
pub const FILE_BYTES: usize = 256 * MIB;
/// Plain text or Markdown. The complete works of Shakespeare are 5.5 MiB.
pub const TEXT_BYTES: usize = 32 * MIB;
/// One HTML or XHTML document.
pub const HTML_BYTES: usize = 16 * MIB;
/// Start tags in one HTML document.
pub const HTML_TAGS: usize = 400_000;
/// Elements inside each other in one HTML document. Deeper ones are read, without their tags.
pub const HTML_DEPTH: usize = 200;
/// Bold, italic and the like inside each other. The HTML parser opens each of these again
/// in every paragraph that follows until it is closed, so a pile of them multiplies.
pub const HTML_FORMATTING_DEPTH: usize = 8;
/// Attributes of one tag, and the length of one tag: beyond either, a tag loses its attributes.
pub const HTML_TAG_ATTRIBUTES: usize = 200;
/// Elements a web page may have for its article to be looked for.
pub const ARTICLE_ELEMENTS: usize = 150_000;
/// Entries in an e-book or a Word file.
pub const ARCHIVE_ENTRIES: usize = 50_000;
/// The list of an archive's entries.
pub const ARCHIVE_DIRECTORY_BYTES: u64 = 16 * MIB as u64;
/// Everything unpacked from one archive, together. Pictures and fonts are never unpacked.
pub const ARCHIVE_UNPACKED_BYTES: u64 = 128 * MIB as u64;
/// What is fetched from an address.
pub const FETCH_BYTES: u64 = 64 * MIB as u64;
/// Redirects followed from an address.
pub const FETCH_REDIRECTS: u32 = 5;
/// One stream of a PDF, unpacked: a page's program, a font, a picture. A page scanned in
/// colour at 600 dots to the inch is 100 MiB.
pub const PDF_STREAM_BYTES: u64 = 256 * MIB as u64;
/// All streams of a PDF, unpacked.
pub const PDF_UNPACKED_BYTES: u64 = 4096 * MIB as u64;
/// One stream packed in a way whose size cannot be told beforehand (LZW, run lengths).
pub const PDF_UNTOLD_STREAM_BYTES: usize = MIB;
/// Everything a PDF draws on all its pages: letters, lines, pictures. A book of 1,000 pages
/// has three million letters.
pub const PDF_DRAWN: u64 = 50_000_000;
