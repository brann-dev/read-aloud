//! Alone in its file so that no other test runs at the same time.

use readaloud_g2p_fallback::{Accent, NeuralG2p};
use std::time::{Duration, Instant};

#[test]
#[cfg_attr(debug_assertions, ignore = "only a release build has to be fast")]
fn two_hundred_words_take_under_a_second() {
    let words: Vec<&str> = include_str!("../tools/golden_words.txt").lines().take(200).collect();
    assert_eq!(words.len(), 200);

    let start = Instant::now();
    let g2p = NeuralG2p::new(Accent::American).unwrap();
    println!("loading: {:?}", start.elapsed());

    let start = Instant::now();
    for word in &words {
        g2p.phonemize(word).unwrap();
    }
    let took = start.elapsed();
    println!("200 words: {took:?}, {:?} per word", took / 200);
    assert!(took < Duration::from_secs(1), "200 words took {took:?}");
}
