# Reading files and web pages in: what was tried

`crates/ingest` on eight real documents, 2026-12-29, each read through afterwards by eye in
part and by script for paragraphs that break off. Times are for a release build on a desktop.

| Format | Tried on | Came out | Wrong with it |
| --- | --- | --- | --- |
| Plain text | A novel from Project Gutenberg, 127,000 words wrapped at 72 columns (37 ms) | Whole paragraphs, 61 chapters, no licence text, no `[Illustration]` | The title page is a row of single words. Chapter I's heading is lost: the file has it inside a picture's caption. The file's name is its title. |
| EPUB | A Gutenberg book with notes, 48,000 words (9 ms) | 38 chapters named as in the book, no notes or their marks, no contents page | The title page is read: this book does not say that it is one. |
| Web, encyclopedia | A long Wikipedia article (15 ms) | All sections with their headings, without references, info box and captions | A formula leaves a gap in its sentence ("(see distance to the horizon) as, where H is"). The author is "Contributors to Wikimedia projects". |
| Web, blog | A long WordPress post with lists (4 ms) | The post without its comments and side bar | No author: the page states only "by". Headings that are bold words in a paragraph stay in it. |
| Word | calibre's demonstration file (4 ms) | Headings, lists and tables as intended; the large first letter joined to its word | Numbered lists lose their numbers (Word keeps them outside the text). Merged cells of a calendar read as loose numbers. |
| PDF, two columns | A 12-page computer science paper from LaTeX (34 ms) | Both columns in order, sentences whole over columns and pages, no captions, notes, tables or references | Formulas set apart are missing ("defined as:" and then the next sentence); short ones in the text are read as letters. Authors and institute become headings. |
| PDF, report | A 48-page US government report (71 ms) | 8 chapters, lists, no running heads | Tables of worded cells are read as two columns, one after the other, so a row's halves are far apart; one line of 1,044 was lost in them. |
| PDF, court opinion | 114 pages with notes that go on over pages (53 ms) | No notes, no running heads, words broken at line ends joined | Its five opinions are chapters all called "Supreme Court of the United States". |

No news article was read: the one site asked refuses programs. The rules for such pages are
tested only on a page made for it (`crates/ingest/tests/web.rs`). Nor was an EPUB with
`epub:type` markings from a publisher, or a file written by Word itself with tracked changes.

**Why the PDF text is put together here and not by a ready-made crate.** All of them get the
letters and mostly the order of columns right. What a listener would hear besides:

| On the two-column paper | Paragraphs | Begin or end in mid-sentence | Captions read out |
| --- | --- | --- | --- |
| `unpdf` 0.68 | 248 | 81 | 21 |
| `pdf-inspector` 1.27 | 257 | 131 | 21 |
| this crate, on `hayro-interpret` | 84 | 0 | 0 |

In the court opinion `unpdf` leaves 113 running heads and feet in the text, `pdf-inspector`
96, this crate none. (The first two columns of figures count the paper's references too,
which this crate leaves out.) Of the lines of 25 letters or more that `pdftotext` finds in
the three files, this crate does not give 422 of 4,682. They were listed and looked through:
notes, captions, tables, references and title pages, but for the one line above.

**Files made to do harm.** 47 of them, up to the sizes that `limits.rs` allows: none crashed
it or needed more than 6 GB of address space, and the heaviest of the text formats not 2 GB.
With the computer idle the slowest took 8 s (many short lines that end in a hyphen; 16 MB of
`<`), most under one. Not covered: a PDF with a part packed by LZW, or one that
calls itself a picture, can still take a few GB.
