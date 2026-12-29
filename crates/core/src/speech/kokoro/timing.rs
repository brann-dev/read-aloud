//! From the model's durations to the time of every word.
//!
//! Kokoro predicts, for every sound it is given, how many frames that sound lasts. The
//! audio it returns is those frames in order, so the place of a sound in the audio is its
//! share of the frames before it.
//!
//! A sound is heard a little before its frames begin. Kokoro's own code takes three
//! frames (75 ms) off the silence at the start for that, and so does this: without it
//! the words here came 40 to 60 ms after the voice (docs/results/speech-engines.md).

use std::ops::Range;

use crate::speech::samples_to_ms;

/// How many frames before its own a sound is heard, as far as the silence at the start
/// allows.
const EARLY_FRAMES: f32 = 3.0;

/// The start and end of each span, in milliseconds from the start of the audio.
///
/// `durations` has one entry for every token the model was given, the padding token at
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
