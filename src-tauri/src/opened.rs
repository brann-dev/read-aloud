//! A document cut into the sentences it is read by.
//!
//! The player is given every chapter at once, as one long list of sentences: the next
//! chapter is then made ready while the last sentence of this one is still being heard, and
//! the reading carries on by itself. The window and the library count sentences by chapter,
//! and this goes from the one to the other.

use std::ops::Range;

use readaloud_core::pauses;
use readaloud_core::speech::WordTiming;
use readaloud_core::text::{self, Passage, estimated_ms as estimated_sentence_ms, utf16_offset};
use readaloud_library::{self as library, DocumentId};
use readaloud_player::{Line, Status};

use crate::contract::{self, Place, Playback, Sentence, Spoken, Word};

pub struct Opened {
    pub id: DocumentId,
    title: String,
    chapters: Vec<Chapter>,
    /// The sentence to carry on from, counted through all chapters.
    pub start: usize,
}

struct Chapter {
    title: Option<String>,
    /// Which paragraphs are headings.
    headings: Vec<usize>,
    /// How many sentences the chapters before it have.
    first: usize,
    sentences: Vec<Cut>,
}

/// A sentence as the window is told of it, and where it was in the chapter's text.
struct Cut {
    said: Sentence,
    pause_after_ms: u32,
    range: Range<usize>,
}

/// A sentence as a guess at a length, and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Length {
    pub chapter: usize,
    /// Counted from 0 in its chapter.
    pub paragraph: usize,
    /// At normal speed, with the silence that follows it.
    pub estimated_ms: u32,
}

/// Which paragraphs of a chapter are headings, as far as the silence around them goes. In many an e-book
/// the chapter's name stands there as any other paragraph, and only the table of contents says what it is.
fn headings(chapter: &library::Chapter) -> Vec<usize> {
    let first = chapter.text.lines().next().unwrap_or_default().trim().to_lowercase();
    let is_name = chapter.title.as_ref().is_some_and(|title| title.trim().to_lowercase() == first);
    let others = chapter.headings.iter().copied().filter(|&paragraph| !is_name || paragraph != 0);
    is_name.then_some(0).into_iter().chain(others).collect()
}

/// The sentences of every chapter. All chapters at once, because how long it is quiet after the last
/// sentence of one goes by the next one.
fn cut(chapters: &[library::Chapter]) -> Vec<Vec<Cut>> {
    let mut standings = Vec::new();
    let mut cut: Vec<Vec<Cut>> = (chapters.iter().enumerate())
        .map(|(number, chapter)| {
            let passage = Passage::from_plain_text(chapter.text.as_str(), "en");
            standings.extend(passage.standings(number, &headings(chapter)));
            let cut = |sentence: &text::Sentence| {
                let text = passage.sentence_text(sentence).to_string();
                let estimated_ms = estimated_sentence_ms(&text);
                Cut {
                    said: Sentence { text, paragraph: sentence.paragraph, estimated_ms },
                    pause_after_ms: 0,
                    range: sentence.range.clone(),
                }
            };
            passage.sentences().iter().map(cut).collect()
        })
        .collect();
    for (sentence, pause_ms) in cut.iter_mut().flatten().zip(pauses::after_each(&standings)) {
        sentence.pause_after_ms = pause_ms;
        sentence.said.estimated_ms = sentence.said.estimated_ms.saturating_add(pause_ms);
    }
    cut
}

fn length_ms(sentences: &[Cut]) -> u32 {
    sentences.iter().fold(0, |length, sentence| length.saturating_add(sentence.said.estimated_ms))
}

/// Guesses how long each chapter of a document takes to say at normal speed, with the silence before the
/// next one: what the library keeps beside the text.
pub fn estimate(chapters: &mut [library::Chapter]) {
    for (sentences, chapter) in cut(chapters).iter().zip(chapters) {
        chapter.estimated_ms = length_ms(sentences);
    }
}

impl Opened {
    pub fn new(document: library::Document) -> Self {
        let mut first = 0;
        let cut = cut(&document.chapters);
        let chapters: Vec<Chapter> = (document.chapters.into_iter().zip(cut))
            .map(|(chapter, sentences)| {
                let cut = Chapter { title: chapter.title, headings: chapter.headings, first, sentences };
                first += cut.sentences.len();
                cut
            })
            .collect();
        let start = document.place.map_or(0, |place| {
            chapters.get(place.chapter).map_or(0, |chapter| {
                let ranges: Vec<_> =
                    chapter.sentences.iter().map(|sentence| sentence.range.clone()).collect();
                chapter.first + place.sentence_among(&ranges)
            })
        });
        Self { id: document.id, title: document.title, chapters, start }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// How long each sentence is guessed to be, through all chapters.
    pub fn lengths(&self) -> impl Iterator<Item = Length> {
        self.chapters.iter().enumerate().flat_map(|(chapter, cut)| {
            cut.sentences.iter().map(move |sentence| Length {
                chapter,
                paragraph: sentence.said.paragraph,
                estimated_ms: sentence.said.estimated_ms,
            })
        })
    }

    /// The same for each chapter.
    pub fn chapter_lengths(&self) -> Vec<u32> {
        self.chapters.iter().map(|chapter| length_ms(&chapter.sentences)).collect()
    }

    /// What the player is to say.
    pub fn lines(&self) -> Vec<Line> {
        let mut lines = Vec::with_capacity(self.chapters.iter().map(|chapter| chapter.sentences.len()).sum());
        for (number, chapter) in self.chapters.iter().enumerate() {
            let next = chapter.sentences.iter().skip(1).map(|next| Some(next.said.paragraph));
            lines.extend(chapter.sentences.iter().zip(next.chain([None])).map(|(sentence, next)| Line {
                text: sentence.said.text.clone(),
                pause_after_ms: sentence.pause_after_ms,
                goes_on: next == Some(sentence.said.paragraph),
                chapter: number,
            }));
        }
        lines
    }

    /// The document as the window shows it, with the sentences of `chapter`, or of the one
    /// `at` is in. `None` when there is no such chapter.
    pub fn document(&self, chapter: Option<usize>, at: usize) -> Option<contract::Document> {
        let here = self.place(at);
        let number = chapter.unwrap_or(here.chapter);
        let shown = self.chapters.get(number)?;
        Some(contract::Document {
            id: self.id,
            title: self.title.clone(),
            chapters: (self.chapters.iter())
                .map(|chapter| contract::Chapter {
                    title: chapter.title.clone(),
                    estimated_ms: length_ms(&chapter.sentences),
                })
                .collect(),
            chapter: number,
            sentences: shown.sentences.iter().map(|sentence| sentence.said.clone()).collect(),
            headings: shown.headings.clone(),
            sentence: if number == here.chapter { here.sentence } else { 0 },
        })
    }

    /// Which sentence of which chapter the player's sentence `at` is.
    pub fn place(&self, at: usize) -> Place {
        // The last of the chapters that begin at or before it. One without sentences begins
        // where the next one does, and is passed over.
        let chapter = self.chapters.partition_point(|chapter| chapter.first <= at).saturating_sub(1);
        let first = self.chapters.get(chapter).map_or(0, |chapter| chapter.first);
        Place { chapter, sentence: at - first }
    }

    /// The player's number for a sentence, if there is such a sentence.
    pub fn number(&self, place: Place) -> Option<usize> {
        let chapter = self.chapters.get(place.chapter)?;
        (place.sentence < chapter.sentences.len()).then_some(chapter.first + place.sentence)
    }

    /// The same place as the library keeps it.
    pub fn kept_place(&self, place: Place) -> Option<library::Place> {
        let sentences = &self.chapters.get(place.chapter)?.sentences;
        Some(library::Place {
            chapter: place.chapter,
            sentence: place.sentence,
            offset: sentences.get(place.sentence)?.range.start,
            before_ms: length_ms(&sentences[..place.sentence]),
        })
    }

    /// What the player says of this document, as the window is told it.
    pub fn playback(&self, status: &Status) -> Playback {
        match status {
            Status::Idle => Playback::Idle(self.place(self.start)),
            Status::Preparing { sentence } => Playback::Preparing(self.place(*sentence)),
            Status::Playing(heard) => Playback::Playing(self.spoken(heard)),
            Status::Paused(heard) => Playback::Paused(self.spoken(heard)),
            Status::Finished => Playback::Finished,
            Status::Failed { sentence, problem } => {
                Playback::Failed { place: self.place(*sentence), problem: problem.into() }
            }
        }
    }

    fn spoken(&self, heard: &readaloud_player::Spoken) -> Spoken {
        let place = self.place(heard.sentence);
        let text = (self.chapters.get(place.chapter))
            .and_then(|chapter| chapter.sentences.get(place.sentence))
            .map_or("", |sentence| sentence.said.text.as_str());
        Spoken {
            place,
            position_ms: heard.position_ms,
            duration_ms: heard.duration_ms,
            words: words(text, &heard.words),
        }
    }
}

/// The words of a sentence's text as the window is told them: it counts in UTF-16 units, and
/// the engine in bytes.
pub fn words(text: &str, timings: &[WordTiming]) -> Vec<Word> {
    let word = |word: &WordTiming| Word {
        start: utf16_offset(text, word.text.start),
        end: utf16_offset(text, word.text.end),
        start_ms: word.start_ms,
        end_ms: word.end_ms,
    };
    timings.iter().map(word).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(chapters: &[&str], place: Option<library::Place>) -> Opened {
        Opened::new(library::Document {
            id: 1,
            title: "T".to_string(),
            chapters: (chapters.iter())
                .map(|text| library::Chapter {
                    title: None,
                    text: (*text).to_string(),
                    headings: Vec::new(),
                    estimated_ms: 0,
                })
                .collect(),
            place,
        })
    }

    #[test]
    fn the_player_gets_every_chapter_and_the_silence_after_each_sentence() {
        let opened = opened(&["One. Two.\n\nThree.", "Four."], None);
        let lines = opened.lines();
        let line = |text: &str, pause_after_ms, goes_on, chapter| Line {
            text: text.to_string(),
            pause_after_ms,
            goes_on,
            chapter,
        };
        // On top of the 0.4 s that are left between two sentences by themselves.
        assert_eq!(
            lines,
            [
                line("One.", 50, true, 0),
                line("Two.", 500, false, 0),
                line("Three.", 1200, false, 0),
                line("Four.", 0, false, 1)
            ]
        );
    }

    #[test]
    fn the_name_that_the_table_of_contents_has_for_a_chapter_is_a_heading_where_it_is_read() {
        let pauses = |title: &str, headings: &[usize]| -> Vec<u32> {
            let mut chapters = crate::testing::chapters(&["THE LAMP\n\nIt was lit.\n\nIt burned."]);
            chapters[0].title = Some(title.to_string());
            chapters[0].headings = headings.to_vec();
            let document = library::Document { id: 1, title: "T".to_string(), chapters, place: None };
            Opened::new(document).lines().iter().map(|line| line.pause_after_ms).collect()
        };
        assert_eq!(pauses("The Lamp", &[]), [700, 500, 0]);
        assert_eq!(pauses("The Lamp", &[0]), [700, 500, 0]);
        assert_eq!(pauses("The Lamp", &[2]), [700, 1200, 0]);
        assert_eq!(pauses("The Lamp and the Sea", &[]), [500, 500, 0], "it is another line");
    }

    #[test]
    fn a_sentence_is_counted_by_chapter_and_through_the_whole() {
        // A chapter that is only a picture has no sentences.
        let opened = opened(&["One. Two.", "", "Three. Four."], None);
        let place = |chapter, sentence| Place { chapter, sentence };
        for (number, expected) in [place(0, 0), place(0, 1), place(2, 0), place(2, 1)].into_iter().enumerate()
        {
            assert_eq!(opened.place(number), expected);
            assert_eq!(opened.number(expected), Some(number));
        }
        for nowhere in [place(0, 2), place(1, 0), place(3, 0)] {
            assert_eq!(opened.number(nowhere), None);
        }
    }

    #[test]
    fn it_begins_at_the_sentence_the_saved_place_is_in_now() {
        // Kept as sentence 7 by a version that cut sentences otherwise: "Four." is at 5.
        let kept = library::Place { chapter: 1, sentence: 7, offset: 5, before_ms: 0 };
        let opened = opened(&["One. Two.", "Tri. Four. Five."], Some(kept));
        assert_eq!(opened.place(opened.start), Place { chapter: 1, sentence: 1 });
        let document = opened.document(None, opened.start).expect("the chapter is there");
        assert_eq!((document.chapter, document.sentence, document.sentences.len()), (1, 1, 3));
        assert_eq!(document.chapters.len(), 2);

        let other = opened.document(Some(0), opened.start).expect("the chapter is there");
        assert_eq!((other.chapter, other.sentence, other.sentences.len()), (0, 0, 2));
        assert_eq!(opened.document(Some(2), opened.start), None);
    }

    #[test]
    fn a_place_is_kept_with_how_much_of_the_chapter_comes_before_it() {
        let opened = opened(&["Zero.", "One. Two.\n\nThree."], None);
        let kept = opened.kept_place(Place { chapter: 1, sentence: 2 }).expect("it is a sentence");
        assert_eq!((kept.chapter, kept.sentence, kept.offset), (1, 2, 11));
        assert_eq!(kept.before_ms, 2 * estimated_sentence_ms("One.") + 50 + 500);
        assert_eq!(opened.kept_place(Place { chapter: 1, sentence: 3 }), None);
    }

    #[test]
    fn words_are_counted_as_the_window_counts() {
        // The accented letter is two bytes and one UTF-16 unit.
        let opened = opened(&["One.", "Caf\u{e9} ok."], None);
        let heard = |sentence, text| readaloud_player::Spoken {
            sentence,
            position_ms: 40,
            duration_ms: 900,
            words: vec![WordTiming { text, start_ms: 500, end_ms: 800 }],
        };
        let Playback::Playing(spoken) = opened.playback(&Status::Playing(heard(1, 6..8))) else {
            panic!("it plays")
        };
        assert_eq!(spoken.place, Place { chapter: 1, sentence: 0 });
        assert_eq!(spoken.words, [Word { start: 5, end: 7, start_ms: 500, end_ms: 800 }]);

        // A sentence the document does not have gets no wrong places.
        let Playback::Paused(spoken) = opened.playback(&Status::Paused(heard(9, 3..5))) else {
            panic!("it is paused")
        };
        assert_eq!((spoken.words[0].start, spoken.words[0].end), (0, 0));
    }
}
