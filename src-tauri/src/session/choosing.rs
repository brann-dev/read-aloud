//! Choosing between the levels, on the screen the sets of voices: what has to happen in the rest of the app when
//! another one is to speak.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use readaloud_core::levels::{Needs, News, STANDARD};
use readaloud_core::speech::{SpeechEngine, SpeechError, Speed, Stop};
use readaloud_core::turns::Patient;

use super::Session;
use crate::contract::{self, Problem, ProblemKind, Setup};
use crate::lock;

/// Said to nobody, to find out how fast this computer is: some twelve seconds of speech.
const TRIAL: [&str; 3] = [
    "Every evening at six, somebody looked up at the dark lantern room and said that it was time for supper.",
    "Nobody remembered who had started the habit, and nobody wanted to be the first to stop.",
    "The sea, of course, did not mind either way.",
];

impl Session {
    pub fn quality(&self) -> contract::Quality {
        self.quality.told()
    }

    /// What the engine that speaks now calls itself, or will when the voices are open.
    pub fn speech_id(&self) -> String {
        self.quality.engine_id(self.quality.using().id)
    }

    /// Has this level speak, from the sentence being heard on. One that is not here is fetched
    /// first, and speaks as soon as it is, unless something else has been chosen by then. Returns
    /// at once: what comes of it is told.
    pub fn choose_quality(self: &Arc<Self>, id: &str) -> Result<(), Problem> {
        let level = self.quality.level(id)?;
        if self.setup() != Setup::Ready {
            return Err(Problem::other("the voices are not here yet"));
        }
        // What is here already is tried all the same: the card may have come back.
        if let Some(problem) =
            self.quality.cannot_be_had(level).filter(|_| !level.is_here(&self.places.voices))
        {
            return Err(problem);
        }
        if self.quality.want(level) {
            let (session, id) = (self.clone(), level.id);
            let begun = std::thread::Builder::new().name("quality".to_string());
            begun.spawn(move || session.bring(id)).map_err(Problem::other)?;
        }
        Ok(())
    }

    fn bring(&self, id: &'static str) {
        if !self.quality.fetch(id) {
            return;
        }
        let _switching = lock(&self.switching);
        if !self.quality.is_next(id) {
            return;
        }
        // What was there before goes on speaking meanwhile.
        let ready = self.quality.engine(id).and_then(|engine| {
            let voice =
                self.quality.level(id).map_or_else(|_| String::new(), |level| self.quality.voice_in(level));
            engine.get_ready(&voice, &Stop::default())?;
            Ok(engine)
        });
        match ready {
            Ok(engine) if self.quality.is_next(id) => {
                let last = self.quality.using().id;
                self.speak_with(id, engine);
                self.quality.let_go(last);
            }
            Ok(engine) => {
                drop(engine);
                self.quality.let_go(id);
            }
            Err(error) => {
                self.quality.could_not_open(id, &error);
            }
        }
    }

    fn speak_with(&self, id: &'static str, engine: Arc<dyn SpeechEngine>) {
        self.quality.use_now(id);
        self.set_engine(engine);
        self.quality.say_again();
        // If it cannot be written down, the next start speaks with the one before.
        let _ = self.change_settings(|settings| settings.quality = id.to_string());
    }

    /// The engine of a level tells something of itself.
    pub(super) fn hear_news(&self, id: &'static str, news: News) {
        match news {
            News::GettingReady { first } => self.quality.is_getting_ready(id, Some(first)),
            News::Ready => self.quality.is_getting_ready(id, None),
            News::Unavailable { lacks, reason } => {
                self.quality.is_getting_ready(id, None);
                self.stand_in(id, Problem { kind: lacks.into(), detail: reason });
            }
        }
    }

    /// The level that speaks can say nothing any more: the first one, which every computer keeps up with,
    /// reads on in its place. Nothing is written down, so the next start tries the one that was chosen.
    pub(super) fn stand_in(&self, id: &'static str, problem: Problem) {
        let _switching = lock(&self.switching);
        if self.quality.using().id != id || id == STANDARD {
            return;
        }
        // If not even that can be opened, the player says that it cannot go on.
        let Ok(engine) = self.quality.engine(STANDARD) else { return };
        self.quality.stand_in(id, problem);
        self.set_engine(engine);
        self.quality.say_again();
        self.quality.let_go(id);
    }

    /// Leaves off fetching a level. What has arrived stays, and it is carried on by choosing it.
    pub fn stop_quality(&self, id: &str) {
        self.quality.stop(id);
    }

    /// Gives back the room that a level takes. Where it is the one that speaks, the standard one
    /// speaks from then on. Refused while something is still to be saved in it.
    pub fn remove_quality(&self, id: &str) -> Result<(), Problem> {
        let level = self.quality.level(id)?;
        if self.savings.need(level.id) {
            let detail = format!("a document is still to be saved in {id}");
            return Err(Problem { kind: ProblemKind::StillNeeded, detail });
        }
        {
            let _switching = lock(&self.switching);
            if self.quality.using().id == level.id && level.id != STANDARD {
                let engine = self.quality.engine(STANDARD).map_err(Problem::other)?;
                self.speak_with(STANDARD, engine);
                self.quality.let_go(level.id);
            }
        }
        self.quality.remove(level.id)
    }

    /// Plays the recording of the voice that would read in this level, which comes with the app: also of a
    /// level that is not here. What is being read pauses.
    pub fn sample_quality(&self, id: &str) -> Result<(), Problem> {
        let level = self.quality.level(id)?;
        self.play_sample(level.id, &self.sample_at(level.id, &self.quality.voice_in(level)))
    }

    /// The same of any of its voices. The window knows it as `LEVEL/VOICE`: two levels can have one voice.
    pub fn sample_voice_of(&self, id: &str, voice: &str) -> Result<(), Problem> {
        let level = self.quality.level(id)?;
        // Whatever comes from a page is made part of a file's name only when it is a voice's id.
        if !level.voices.iter().any(|known| known.id == voice) {
            return Err(Problem::other(SpeechError::UnknownVoice(voice.to_string())));
        }
        self.play_sample(&format!("{id}/{voice}"), &self.sample_at(level.id, voice))
    }

    /// Finds out how the levels suit this computer: which graphics cards it has, and how fast it is, unless
    /// that is known: it says something to nobody, when nobody waits for anything. Returns at once, and tells
    /// afterwards.
    pub fn try_quality(self: &Arc<Self>) {
        let session = self.clone();
        // Without a thread for it, nobody is told that there is a card, and nothing else is lost.
        let _ = std::thread::Builder::new().name("cards".to_string()).spawn(move || {
            session.quality.look_for_cards();
        });
        let using = self.quality.using();
        let is_measured = |id| self.quality.share(id).is_some_and(|share| share.measured);
        let mut untried: Vec<&'static str> = Vec::new();
        if !is_measured(using.id) {
            untried.push(using.id);
        }
        // How fast a graphics card is says nothing of the sets that the processor speaks.
        if matches!(using.needs, Needs::Card { .. }) && self.quality.share(STANDARD).is_none() {
            untried.push(STANDARD);
        }
        if untried.is_empty() {
            // The window may have been told before that was.
            return self.quality.say_again();
        }
        if self.setup() != Setup::Ready || self.trying.swap(true, Ordering::SeqCst) {
            return;
        }
        let session = self.clone();
        let begun = std::thread::Builder::new().name("trying".to_string()).spawn(move || {
            for id in untried {
                session.try_out(id);
                session.quality.say_again();
            }
            session.trying.store(false, Ordering::SeqCst);
        });
        if begun.is_err() {
            self.trying.store(false, Ordering::SeqCst);
        }
    }

    fn try_out(&self, id: &'static str) {
        let (Ok(level), Ok(engine)) = (self.quality.level(id), self.quality.engine(id)) else { return };
        let engine = Patient::new(engine, self.turns.clone());
        let voice = self.quality.voice_in(level);
        for sentence in TRIAL {
            let _ = engine.speak(sentence, &voice, Speed::NORMAL);
        }
        drop(engine);
        if self.quality.using().id != id {
            self.quality.let_go(id);
        }
    }

    /// The level that speaks does not keep up, and the person stays with it.
    pub fn stay_with_quality(&self) {
        self.quality.stay();
    }
}
