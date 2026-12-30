//! Where one sentence ends and the next one begins, in the sound of several that were said in one go.
//!
//! The words' times say about where: they are a few hundredths of a second off. Between the two words it is
//! quiet for a moment, and in the middle of the quietest place there is the cut. What of that quiet is kept on
//! either side is not decided here: every sentence is given the same (`readaloud_core::speech::Finish`).

use readaloud_word_times::Said;

/// The sound is looked at in steps of so many milliseconds.
const STEP_MS: usize = 5;
/// How loud it is in one of them is told by so many around it: a gap of a few hundredths of a second, as there
/// is before a "t", is no pause.
const AROUND: usize = 6;
/// The times of the two words can be so far off.
const OFF_MS: u32 = 150;
/// So long every place has only quiet around it, in a pause between two sentences: a pause of an eighth of a
/// second. Nearly all are twice as long and more.
const PAUSE_MS: usize = 60;
/// And this much quieter than the voice: 26 dB.
const QUIET: f32 = 0.0025;

/// A place to cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cut {
    /// The sample.
    pub at: usize,
    /// It is in a pause, and not only where the voice is a little quieter.
    pub is_pause: bool,
}

/// Where to cut between `last`, a sentence's last word, and `next`, the first one after it.
pub(crate) fn between(sound: &[f32], rate: u32, last: Said, next: Said) -> Cut {
    let step = (rate as usize * STEP_MS / 1000).max(1);
    let steps = sound.len() / step;
    // Not beyond the middle of either word, however short it is.
    let middle = |word: Said| word.start_ms.midpoint(word.end_ms);
    let from = last.end_ms.saturating_sub(OFF_MS).max(middle(last)) as usize / STEP_MS;
    let to = (next.start_ms + OFF_MS).min(middle(next)) as usize / STEP_MS;
    let to = to.min(steps);
    if from >= to {
        let at = (last.end_ms.midpoint(next.start_ms) as usize * rate as usize / 1000).min(sound.len());
        return Cut { at, is_pause: false };
    }
    let first = from.saturating_sub(AROUND);
    let end = (to + AROUND + 1).min(steps);
    let power: Vec<f32> =
        sound[first * step..end * step].chunks_exact(step).map(|one| power_of(one, step, 0)).collect();
    let loudness = |at: usize| {
        let around = at.saturating_sub(first + AROUND)..(at - first + AROUND + 1).min(power.len());
        power[around.clone()].iter().sum::<f32>() / around.len() as f32
    };
    let loud: Vec<f32> = (from..to).map(loudness).collect();
    let quietest = loud.iter().copied().fold(f32::INFINITY, f32::min);
    // In a pause every place is about as quiet as the quietest, and its middle is the furthest from both.
    let is_quiet = |power: &f32| *power <= quietest * 4.0 + 1e-9;
    let (mut best, mut run) = (0..0, 0);
    for (at, power) in loud.iter().enumerate() {
        if is_quiet(power) {
            if at + 1 - run > best.len() {
                best = run..at + 1;
            }
        } else {
            run = at + 1;
        }
    }
    let word = last.start_ms as usize / STEP_MS..(last.end_ms as usize / STEP_MS).min(steps);
    let voice = word.map(|at| power_of(sound, step, at)).fold(0.0, f32::max);
    let is_silent = |power: &&f32| **power <= voice * QUIET;
    let silent = loud[best.clone()].iter().filter(is_silent).count() * STEP_MS;
    Cut { at: (from + best.start.midpoint(best.end)) * step, is_pause: silent >= PAUSE_MS }
}

fn power_of(sound: &[f32], step: usize, at: usize) -> f32 {
    sound[at * step..(at + 1) * step].iter().map(|sample| sample * sample).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 24_000;

    /// So many milliseconds of a hum or of quiet, one after another.
    fn sound(parts: &[(usize, f32)]) -> Vec<f32> {
        let mut sound = Vec::new();
        for (ms, loud) in parts {
            let begun = sound.len();
            sound.extend((0..ms * 24).map(|n| loud * ((begun + n) as f32 * 0.05).sin()));
        }
        sound
    }

    fn said(start_ms: u32, end_ms: u32) -> Said {
        Said { start_ms, end_ms }
    }

    fn at_ms(sample: usize) -> usize {
        sample / 24
    }

    #[test]
    fn it_is_the_middle_of_the_pause_also_where_the_times_are_a_little_off() {
        // With the sound of a room in it.
        let sound = sound(&[(500, 0.3), (300, 0.002), (400, 0.3)]);
        for (last, next) in [(500, 800), (560, 780), (430, 860), (650, 650)] {
            let Cut { at, is_pause } = between(&sound, RATE, said(200, last), said(next, 1100));
            assert!(at_ms(at).abs_diff(650) <= 40 && is_pause, "{} for {last} and {next}", at_ms(at));
        }
    }

    #[test]
    fn the_moment_before_a_hard_sound_is_no_pause() {
        // "But | at": 40 ms of nothing inside the first word, and 120 between the two.
        let sound = sound(&[(400, 0.3), (40, 0.0), (60, 0.3), (120, 0.001), (300, 0.3)]);
        let Cut { at, is_pause } = between(&sound, RATE, said(250, 500), said(620, 800));
        assert!((505..=615).contains(&at_ms(at)) && is_pause, "{}", at_ms(at));
    }

    #[test]
    fn without_a_pause_it_is_where_the_voice_is_the_quietest() {
        let sound = sound(&[(500, 0.3), (60, 0.05), (500, 0.3)]);
        let Cut { at, is_pause } = between(&sound, RATE, said(300, 530), said(530, 700));
        assert!((495..=565).contains(&at_ms(at)) && !is_pause, "{}", at_ms(at));
    }

    #[test]
    fn it_is_never_outside_the_sound() {
        let quiet = sound(&[(100, 0.0)]);
        for (last, next) in
            [(said(0, 0), said(0, 0)), (said(90, 100), said(100, 100)), (said(500, 600), said(700, 800))]
        {
            assert!(between(&quiet, RATE, last, next).at <= quiet.len());
        }
    }
}
