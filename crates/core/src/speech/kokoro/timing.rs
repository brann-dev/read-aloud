//! From the model's durations to the time of every word.
//!
//! Kokoro predicts, for every sound it is given, how long that sound lasts. It divides that
//! by the speed, and rounds it to whole frames ([`frames`]). The audio it returns is those
//! frames in order, so the place of a sound in the audio is its share of the frames before it.
//!
//! A sound is heard a little before its frames begin. Kokoro's own code takes three
//! frames (75 ms) off the silence at the start for that, and so does this: without it
//! the words here came 40 to 60 ms after the voice (docs/results/speech-engines.md).

use std::ops::Range;

use crate::speech::samples_to_ms;

/// How many frames before its own a sound is heard, as far as the silence at the start
/// allows.
const EARLY_FRAMES: f32 = 3.0;

/// How many frames of the audio a sound gets, from the duration the model returns for it.
///
/// The model returns the duration as it was before it rounded it itself, to the nearest even
/// number for a half and never to less than one. The audio is made of the rounded ones: going
/// by the others puts words up to 60 ms elsewhere at normal speed, and up to 0.2 s at others.
pub(crate) fn frames(duration: f32) -> f32 {
    duration.round_ties_even().max(1.0)
}

/// The start and end of each span, in milliseconds from the start of the audio.
///
/// `durations`, in frames, has one entry for every token the model was given, the padding token at
/// each end included; `spans` are ranges of tokens counted without that padding. A span
/// that reaches past the durations gets the end of the audio.
pub(crate) fn word_times(
    durations: &[f32],
    samples: usize,
    sample_rate: u32,
    spans: &[Range<usize>],
) -> Vec<(u32, u32)> {
    let mut before = Vec::with_capacity(durations.len() + 1);
    let mut total = 0.0_f64;
    before.push(0.0);
    for duration in durations {
        total += f64::from(duration.max(0.0));
        before.push(total);
    }
    let early = durations.first().map_or(0.0, |&lead| f64::from(lead.clamp(0.0, EARLY_FRAMES)));
    let at = |token: usize| -> u32 {
        // +1 steps over the padding token at the start.
        let frames = before.get(token + 1).map_or(total, |&frames| (frames - early).max(0.0));
        if total <= 0.0 {
            return 0;
        }
        let sample = (frames / total * samples as f64).round() as usize;
        samples_to_ms(sample.min(samples), sample_rate)
    };
    spans.iter().map(|span| (at(span.start), at(span.end).max(at(span.start)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_get_their_share_of_the_audio() {
        // No silence at the start, 2 tokens of "hi", a space, 3 tokens of "you", pad: 10 frames.
        let durations = [0.0, 1.0, 1.0, 1.0, 3.0, 1.0, 1.0, 2.0];
        let times = word_times(&durations, 24_000, 24_000, &[0..2, 3..6]);
        assert_eq!(times, [(0, 200), (300, 800)]);
    }

    #[test]
    fn a_sound_gets_whole_frames_and_at_least_one_as_the_model_does_it() {
        let rounded: Vec<f32> = [0.2, 0.5, 1.5, 2.4, 2.5, 3.5, 7.0].into_iter().map(frames).collect();
        assert_eq!(rounded, [1.0, 1.0, 2.0, 2.0, 2.0, 4.0, 7.0]);
    }

    #[test]
    fn words_are_where_the_audio_has_them_at_every_speed() {
        // As the model gives them: a silence, a word of five sounds, a space, a word of three.
        let normal = [11.6_f32, 2.4, 0.9, 3.2, 1.4, 2.7, 1.8, 2.2, 3.6, 4.4, 17.9];
        for speed in crate::speech::Speed::ALL {
            let frames: Vec<f32> =
                normal.iter().map(|duration| frames(duration / speed.factor() as f32)).collect();
            let samples = 600 * frames.iter().sum::<f32>() as usize;
            let times = word_times(&frames, samples, 24_000, &[0..5, 6..9]);
            // A frame is 25 ms, and a word is heard three frames early.
            let before = |sounds: usize| (frames[..sounds].iter().sum::<f32>() as u32 - 3) * 25;
            assert_eq!(times, [(before(1), before(6)), (before(7), before(10))], "at {speed}");
            assert!(times[1].1 <= samples_to_ms(samples, 24_000), "at {speed}");
        }
    }

    #[test]
    fn words_come_three_frames_early_when_the_silence_at_the_start_allows() {
        // 5 frames of silence, then two words of 5 frames each, 5 frames at the end.
        let long_lead = word_times(&[5.0, 5.0, 5.0, 5.0], 20_000, 10_000, &[0..1, 1..2]);
        assert_eq!(long_lead, [(200, 700), (700, 1200)]);
        // Only 1 frame of silence: the words cannot start before the audio does.
        let short_lead = word_times(&[1.0, 5.0, 5.0, 9.0], 20_000, 10_000, &[0..1, 1..2]);
        assert_eq!(short_lead, [(0, 500), (500, 1000)]);
    }

    #[test]
    fn no_durations_puts_everything_at_the_start() {
        assert_eq!(word_times(&[], 24_000, 24_000, &[0..2]), [(0, 0)]);
        assert_eq!(word_times(&[0.0, 0.0], 24_000, 24_000, &[0..1]), [(0, 0)]);
    }

    #[test]
    fn a_span_past_the_end_stops_at_the_end() {
        let times = word_times(&[1.0, 1.0, 1.0], 3_000, 24_000, &[1..9]);
        assert_eq!(times, [(41, 125)]);
    }

    #[test]
    fn negative_durations_count_as_nothing() {
        let times = word_times(&[0.0, 1.0, -5.0, 1.0], 2_400, 24_000, &[0..1, 1..2]);
        assert_eq!(times, [(0, 50), (50, 50)]);
    }
}
