//! The document that is being read: which one it is, where the voice is in it, and keeping
//! that place in the library.

use std::sync::{Arc, Mutex};

use readaloud_library::{self as library, DocumentId};
use readaloud_player::{Player, Status, TextId};

use crate::contract::{self, Event, Heard, Place, Playback, Tell};
use crate::lock;
use crate::opened::Opened;
use crate::shelf::Shelf;

pub struct Reader {
    tell: Tell,
    shelf: Arc<Shelf>,
    now: Mutex<Now>,
}

struct Now {
    open: Option<Open>,
    /// The last word on the playback, as the window was told it.
    playback: Playback,
}

struct Open {
    /// What the player calls it.
    text: TextId,
    opened: Opened,
    title: String,
    /// The chapter the window was told of.
    chapter: usize,
    /// The place that the library has by now.
    kept: Option<Place>,
    /// Somebody has listened to it elsewhere since the player was at its place, and this is
    /// the player's number for the sentence they came to.
    moved: Option<usize>,
}

impl Open {
    fn reading(&self) -> contract::Reading {
        contract::Reading { id: self.opened.id, title: self.title.clone(), chapter: self.chapter }
    }
}

impl Reader {
    pub fn new(tell: Tell, shelf: Arc<Shelf>) -> Self {
        let now = Mutex::new(Now { open: None, playback: Playback::Idle(Place::default()) });
        Self { tell, shelf, now }
    }

    pub fn reading(&self) -> Option<contract::Reading> {
        lock(&self.now).open.as_ref().map(Open::reading)
    }

    pub fn playback(&self) -> Playback {
        lock(&self.now).playback.clone()
    }

    /// Makes this the document that is read. Whatever was playing stops. `None`, and nothing
    /// changes, for a document without chapters.
    pub fn open(&self, document: library::Document, player: &Player) -> Option<contract::Document> {
        let opened = Opened::new(document);
        let shown = opened.document(None, opened.start)?;
        let mut now = lock(&self.now);
        let open = Open {
            // While this is locked, so that no report about the text is taken for a stray.
            text: player.load(opened.lines(), opened.start),
            title: opened.title().to_string(),
            chapter: opened.place(opened.start).chapter,
            kept: None,
            moved: None,
            opened,
        };
        self.put(&mut now, Some(open));
        Some(shown)
    }

    /// Stops reading this document, if it is the one that is read.
    pub fn close(&self, id: DocumentId, player: &Player) {
        let mut now = lock(&self.now);
        if now.open.as_ref().is_some_and(|open| open.opened.id == id) {
            player.load(Vec::new(), 0);
            self.put(&mut now, None);
        }
    }

    /// Tells the window while it is locked, here and in `hear`: what the window is told about
    /// one document can then never come after the news that another is being read.
    fn put(&self, now: &mut Now, open: Option<Open>) {
        now.playback = open
            .as_ref()
            .map_or(Playback::Idle(Place::default()), |open| open.opened.playback(&Status::Idle));
        (self.tell)(Event::Reading(open.as_ref().map(Open::reading)));
        (self.tell)(Event::Playback(now.playback.clone()));
        now.open = open;
    }

    pub fn rename(&self, id: DocumentId, title: &str) {
        let mut now = lock(&self.now);
        if let Some(open) = now.open.as_mut().filter(|open| open.opened.id == id) {
            open.title = title.to_string();
            (self.tell)(Event::Reading(Some(open.reading())));
        }
    }

    /// The player's number for a sentence of the document that is read.
    pub fn number(&self, place: Place) -> Option<usize> {
        lock(&self.now).open.as_ref().and_then(|open| open.opened.number(place))
    }

    /// Somebody has come to `place` in a document elsewhere, or to its end. If it is the one
    /// that is open here, and nothing of it is being read aloud, it carries on from there.
    pub fn follow(&self, Heard { id, place }: Heard) {
        let mut now = lock(&self.now);
        if matches!(now.playback, Playback::Playing(_) | Playback::Preparing(_)) {
            return;
        }
        let Some(open) = now.open.as_mut().filter(|open| open.opened.id == id) else { return };
        let Some(sentence) = place.map_or(Some(0), |place| open.opened.number(place)) else { return };
        open.moved = Some(sentence);
        open.kept = place;
        if let Some(Place { chapter, .. }) = place
            && chapter != open.chapter
        {
            open.chapter = chapter;
            (self.tell)(Event::Reading(Some(open.reading())));
        }
        let playback = place.map_or(Playback::Finished, Playback::Idle);
        if playback != now.playback {
            now.playback = playback;
            (self.tell)(Event::Playback(now.playback.clone()));
        }
    }

    /// The sentence to carry on from, where that is another one than the player is at.
    pub fn moved(&self) -> Option<usize> {
        lock(&self.now).open.as_ref().and_then(|open| open.moved)
    }

    /// Takes what the player reports, tells the window, and keeps the place.
    pub fn hear(&self, text: TextId, status: &Status) {
        let mut now = lock(&self.now);
        let Some(open) = now.open.as_mut().filter(|open| open.text == text) else { return };
        match status {
            Status::Preparing { .. } | Status::Playing(_) => open.moved = None,
            // About a place that somebody has gone on from.
            _ if open.moved.is_some() => return,
            _ => {}
        }
        let playback = open.opened.playback(status);
        if let Some(Place { chapter, .. }) = playback.place()
            && chapter != open.chapter
        {
            open.chapter = chapter;
            (self.tell)(Event::Reading(Some(open.reading())));
        }
        if playback != now.playback {
            now.playback = playback;
            (self.tell)(Event::Playback(now.playback.clone()));
        }
        // What is still being made ready has not been heard, and may never be.
        match status {
            Status::Playing(_) | Status::Paused(_) => self.keep(&mut now),
            Status::Finished => {
                if let Some(open) = &mut now.open {
                    open.kept = None;
                    self.shelf.finish(open.opened.id);
                    (self.tell)(Event::Heard(Heard { id: open.opened.id, place: None }));
                }
            }
            Status::Idle | Status::Preparing { .. } | Status::Failed { .. } => {}
        }
    }

    /// Keeps the place the listener has asked to go to as well, also when nothing of it has
    /// been heard yet: for when the document is about to be left.
    pub fn keep_place(&self) {
        let mut now = lock(&self.now);
        if matches!(now.playback, Playback::Preparing(_) | Playback::Playing(_) | Playback::Paused(_)) {
            self.keep(&mut now);
        }
    }

    /// Writes only when the sentence is another one than the library has. Under the lock, so
    /// that whoever opens the document next finds what was written.
    fn keep(&self, now: &mut Now) {
        let place = now.playback.place();
        let Some(open) = now.open.as_mut().filter(|open| open.kept != place) else { return };
        open.kept = place;
        if let Some(kept) = place.and_then(|place| open.opened.kept_place(place)) {
            self.shelf.save_place(open.opened.id, &kept);
            (self.tell)(Event::Heard(Heard { id: open.opened.id, place }));
        }
    }
}
