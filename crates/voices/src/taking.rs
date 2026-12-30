//! One sentence on its way out of a [`Run`] to whoever has asked for it: whole or as far as it is there, and once
//! more where words were left out.

use std::sync::Arc;
use std::time::{Duration, Instant};

use readaloud_core::speech::{Finish, Piece, Speaking, SpeechError, Speed, Stop, Utterance, Written};
use readaloud_core::text::estimated_ms;
use readaloud_word_times::Said;

use crate::engine::{OnCard, OneVoice, TRIES, has_words};
use crate::run::{Broken, LOOK_AGAIN, Look, Run, Sentence, left_out};
use crate::{SAMPLE_RATE, feeding};

/// Somebody who may wait no longer than this waits now, and hears the sentence as soon as it can be begun.
const HURRY: Duration = Duration::from_millis(1500);
/// No piece is shorter than this when it is heard: the next one is made meanwhile. It is a little less than
/// with the engines that run on the processor, since on a card more is made in that time.
const LEAST: Duration = Duration::from_millis(1200);
/// As with the other engines: of a longer wait so much goes to speaking.
const SPEAKING: f64 = 0.85;
/// A sentence in which words seem to be left out is said again so many times, each time in another way. The
/// one with the fewest left out is taken.
const TAKES: u32 = 3;
/// But not where somebody would have to wait for that. How long there is time, they say with less than all of
/// the sound that they still have.
const AT_MOST: f64 = 1.3;

/// A sentence that is being taken out of a run.
pub(crate) struct Taking<'a> {
    engine: &'a OnCard,
    sentence: Sentence,
    /// What comes after it in its paragraph.
    next: Vec<String>,
    voice: &'a OneVoice,
    speed: Speed,
    finish: Finish,
    joined: Option<(Arc<Run>, usize)>,
    tries: u32,
    /// In which way it is being said.
    take: u32,
    /// How it was said before, with how many words left out.
    best: Option<AsSaid>,
    over: bool,
}

/// A sentence that has been said.
struct AsSaid {
    sound: Vec<f32>,
    said: Vec<Said>,
    /// Words that seem to be missing.
    left_out: Vec<Said>,
}

impl<'a> Taking<'a> {
    pub fn new(
        engine: &'a OnCard,
        sentence: Sentence,
        next: &[&str],
        voice: &'a OneVoice,
        speed: Speed,
    ) -> Self {
        let finish = Finish::new(SAMPLE_RATE, speed, voice.gain, sentence.words.clone());
        let next = next.iter().filter(|next| has_words(next)).map(ToString::to_string).collect();
        let (joined, best) = (None, None);
        Self { engine, sentence, next, voice, speed, finish, joined, tries: 0, take: 0, best, over: false }
    }
}

impl Speaking for Taking<'_> {
    fn next(&mut self, patience: Duration, stop: &Stop) -> Result<Option<Piece>, SpeechError> {
        if self.over {
            return Ok(None);
        }
        if !has_words(&self.sentence.written) {
            self.over = true;
            return Ok(Some(Piece { utterance: Utterance::nothing(SAMPLE_RATE), rest_ms: None }));
        }
        let shared = self.engine.shared.clone();
        let begun = Instant::now();
        let until = (patience < Duration::MAX).then(|| begun + patience.mul_f64(AT_MOST));
        loop {
            let (run, at) = self.join(stop)?;
            if stop.is_asked() {
                self.leave(true);
                return Err(SpeechError::Stopped);
            }
            let made = run.samples();
            match run.look(at, &shared.times) {
                Look::Whole(sound) => {
                    self.leave(false);
                    if let Some(AsSaid { sound, said, .. }) = self.judge(&run, sound, until, stop)? {
                        self.over = true;
                        return Ok(Some(self.finish.end(&sound, &said)));
                    }
                    continue;
                }
                Look::Part { sound, said } => {
                    if self.is_time(patience, begun, &run, &said)
                        && let Some(piece) = self.finish.so_far(&sound, &said)
                    {
                        return Ok(Some(piece));
                    }
                }
                Look::NoMore => {}
                Look::Broken(broken) => {
                    self.leave(false);
                    // It was only asked for once more.
                    if let Some(AsSaid { sound, said, .. }) = self.best.take() {
                        self.over = true;
                        return Ok(Some(self.finish.end(&sound, &said)));
                    }
                    let goes_on = matches!(broken, Broken::Failed(_) | Broken::LeftOff);
                    // Half of a sentence cannot be gone on with: another run would say it in another way.
                    if !goes_on || self.finish.given() > 0 || self.tries >= TRIES {
                        self.over = true;
                        return Err(match broken {
                            Broken::LeftOff => SpeechError::Model("it was left off".to_string()),
                            broken => broken.into(),
                        });
                    }
                    self.tries += u32::from(broken != Broken::LeftOff);
                    continue;
                }
            }
            run.wait(made, LOOK_AGAIN, stop);
        }
    }
}

impl Taking<'_> {
    /// The run that this sentence is in, begun if there is none.
    fn join(&mut self, stop: &Stop) -> Result<(Arc<Run>, usize), SpeechError> {
        if let Some(joined) = &self.joined {
            return Ok(joined.clone());
        }
        let (shared, voice) = (&self.engine.shared, self.voice.voice.id.as_str());
        let is_new = self.take > 0;
        let found = if is_new { None } else { shared.join(&self.sentence, voice) };
        let joined = match found {
            Some(found) => found,
            None => shared.begin(Run::new(voice, self.take, self.together()?), !is_new, stop)?,
        };
        self.joined = Some(joined.clone());
        Ok(joined)
    }

    fn as_said(&self, sound: Vec<f32>) -> AsSaid {
        let sounds: Vec<&str> = self.sentence.sounds.iter().map(String::as_str).collect();
        let said = self.engine.shared.times.of(&sound, SAMPLE_RATE, &sounds);
        AsSaid { left_out: left_out(&said, &sounds), sound, said }
    }

    /// Takes a sentence that has been said to its end, or nothing where it is to be said once more: some of its
    /// words were left out, and nobody has heard any of it.
    fn judge(
        &mut self,
        run: &Arc<Run>,
        sound: Vec<f32>,
        until: Option<Instant>,
        stop: &Stop,
    ) -> Result<Option<AsSaid>, SpeechError> {
        let now = self.as_said(sound);
        if now.left_out.is_empty() || self.finish.given() > 0 {
            return Ok(Some(now));
        }
        let quickness = run.quickness().max(0.01);
        let is_time_for = |samples: usize| {
            let takes = Duration::from_secs_f64(samples as f64 / f64::from(SAMPLE_RATE) / quickness);
            until.is_none_or(|until| Instant::now() + takes <= until)
        };
        let pieces = if run.sentences.len() == 1 { run.pieces() } else { Vec::new() };
        if pieces.len() > 1 {
            return self.mend(now, pieces, &is_time_for, stop).map(Some);
        }
        let is_time = is_time_for(now.sound.len());
        let best = match self.best.take() {
            Some(before) if before.left_out.len() <= now.left_out.len() => before,
            _ => now,
        };
        if best.left_out.is_empty() || self.take + 1 >= TAKES || !is_time {
            return Ok(Some(best));
        }
        self.best = Some(best);
        self.take += 1;
        Ok(None)
    }

    /// Of a long sentence, which the engine is given in several pieces, only those are said again in which words
    /// were left out.
    fn mend(
        &self,
        mut best: AsSaid,
        mut pieces: Vec<(String, Vec<f32>)>,
        is_time_for: &dyn Fn(usize) -> bool,
        stop: &Stop,
    ) -> Result<AsSaid, SpeechError> {
        for take in 1..TAKES {
            // By where in the sound they should be.
            let mut end = 0;
            let ends: Vec<usize> = pieces
                .iter()
                .map(|(_, sound)| {
                    end += sound.len();
                    end * 1000 / SAMPLE_RATE as usize
                })
                .collect();
            let piece_of = |word: &Said| ends.partition_point(|end| *end <= word.start_ms as usize);
            let mut lacking: Vec<usize> = best.left_out.iter().map(piece_of).collect();
            lacking.dedup();
            for at in lacking {
                let Some((text, sound)) = pieces.get(at) else { continue };
                if !is_time_for(sound.len()) {
                    return Ok(best);
                }
                let Some(sound) = self.say_piece(text, take, stop)? else { return Ok(best) };
                let before = std::mem::replace(&mut pieces[at].1, sound);
                let whole = pieces.iter().flat_map(|(_, sound)| sound).copied().collect();
                let now = self.as_said(whole);
                if now.left_out.len() < best.left_out.len() {
                    best = now;
                } else {
                    pieces[at].1 = before;
                }
            }
        }
        Ok(best)
    }

    /// The sound of a piece by itself, or nothing if it cannot be had.
    fn say_piece(&self, text: &str, take: u32, stop: &Stop) -> Result<Option<Vec<f32>>, SpeechError> {
        let shared = &self.engine.shared;
        // Nobody asks for a sentence without a text, and so nobody else is given this one.
        let piece = Sentence::new("", String::new(), Written { text: text.to_string(), words: Vec::new() });
        let (run, at) = shared.begin(Run::new(&self.voice.voice.id, take, vec![piece]), false, stop)?;
        let sound = loop {
            if stop.is_asked() {
                shared.leave(&run, true);
                return Err(SpeechError::Stopped);
            }
            match run.look(at, &shared.times) {
                Look::Whole(sound) => break Some(sound),
                Look::Broken(_) => break None,
                Look::Part { .. } | Look::NoMore => run.wait(run.samples(), LOOK_AGAIN, stop),
            }
        };
        shared.leave(&run, false);
        Ok(sound)
    }

    /// This sentence and as many after it as are said in one go.
    fn together(&self) -> Result<Vec<Sentence>, SpeechError> {
        let mut together = vec![self.sentence.clone()];
        let mut letters = self.sentence.written.chars().count();
        for next in &self.next {
            let next = self.engine.sentence(next, self.voice)?;
            letters += 1 + next.written.chars().count();
            if !feeding::go_together(self.engine.set.engine, letters) {
                break;
            }
            // One in which nothing is said would have no place in the sound.
            if has_words(&next.written) && !next.sounds.is_empty() {
                together.push(next);
            }
        }
        Ok(together)
    }

    /// Whether the words that have been said are to be handed over now.
    fn is_time(&self, patience: Duration, begun: Instant, run: &Run, said: &[Said]) -> bool {
        if patience == Duration::MAX {
            return false;
        }
        if patience > HURRY {
            return begun.elapsed() >= patience.mul_f64(SPEAKING);
        }
        // Somebody hears nothing. The sentence can begin when it will not stop again before its end: at once,
        // where more is made in a second than is heard in one.
        let speed = self.speed.factor();
        let heard = |ms: u32| f64::from(ms) / 1000.0 / speed;
        let given = self.finish.given();
        let ready =
            heard(said.last().map_or(0, |word| word.end_ms)) - given as f64 / f64::from(SAMPLE_RATE) / speed;
        let head_start = heard(estimated_ms(&self.sentence.text)) * (1.0 - run.quickness() / speed);
        ready >= LEAST.as_secs_f64().max(if given == 0 { head_start } else { 0.0 })
    }

    fn leave(&mut self, wants_no_more: bool) {
        if let Some((run, _)) = self.joined.take() {
            self.engine.shared.leave(&run, wants_no_more);
        }
    }
}

impl Drop for Taking<'_> {
    fn drop(&mut self) {
        self.leave(true);
    }
}
