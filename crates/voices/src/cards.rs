//! Which graphics card does the work, and what is to be expected of it before it has done any.

use crate::levels::Parts;
use crate::{Card, CardKind, Failure, Patience, Program, Speaker, VoicesError};

/// For tests and while working on the app: a part of the name of the card to use, whichever others there are,
/// as in `RTX 3090`. Not its number, which is another one where the program finds other libraries: in an
/// AppImage the two cards of one computer were numbered the other way round (2026-12-30).
const NAMED_BY: &str = "READALOUD_VOICES_CARD";

/// How a set of voices suits the cards of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suits {
    /// There is a card with enough memory of its own.
    Well,
    /// It shares the computer's memory, or nobody knows how much it has: it may be too slow.
    Perhaps,
    No(WhyNot),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyNot {
    NoCard,
    /// The one with the most has so much.
    TooLittleMemory {
        has_mb: u64,
    },
    /// The program that works on the card could not be started, or cannot say which cards there are.
    CannotStart,
    /// The system is older than what that program needs.
    OlderSystem,
}

/// What the program that works on a card said for itself when it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub version: String,
    /// What speaks in it. Nothing in one that was built without.
    pub engine: Option<String>,
    pub cards: Result<Vec<Card>, String>,
}

/// Starts the program, asks it for the cards, and has it end again. On a Mac that takes a quarter of a minute
/// the first time.
pub fn ask(parts: &Parts) -> Result<Answer, String> {
    let program = Program {
        helper: parts.helper.clone(),
        library: parts.library.clone(),
        // It opens nothing.
        voices: parts.library.clone(),
        driver_cache: parts.drivers.clone(),
    };
    let speaker = Speaker::new(program, Patience::default(), |_| {});
    let (version, engine) = speaker.greeting().map_err(|error| error.to_string())?;
    let cards = speaker.cards().map_err(|error| match error {
        VoicesError::Failed { failure: Failure::NoEngine, reason } => reason,
        error => error.to_string(),
    });
    Ok(Answer { version, engine, cards })
}

/// The cards of this computer, or why nothing can be made on one.
pub fn look(parts: &Parts) -> Result<Vec<Card>, WhyNot> {
    if is_too_old() {
        return Err(WhyNot::OlderSystem);
    }
    ask(parts).and_then(|answer| answer.cards).map_err(|_| WhyNot::CannotStart)
}

/// audio.cpp's library asks for macOS 13.3, and the app for 13.0.
#[cfg(target_os = "macos")]
fn is_too_old() -> bool {
    let version = std::process::Command::new("sw_vers").arg("-productVersion").output();
    version.is_ok_and(|version| is_before_13_3(&String::from_utf8_lossy(&version.stdout)))
}

#[cfg(not(target_os = "macos"))]
fn is_too_old() -> bool {
    false
}

/// One that cannot be read is taken for a new one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn is_before_13_3(version: &str) -> bool {
    let mut parts = version.trim().split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) < (13, 3),
        (Some(Ok(major)), None) => major <= 13,
        _ => false,
    }
}

/// The card to use: the one with the most memory of its own. Without such a one, any that there is.
pub fn pick(cards: &[Card]) -> Option<&Card> {
    let named = std::env::var(NAMED_BY).ok();
    pick_with(cards, named.as_deref())
}

fn pick_with<'a>(cards: &'a [Card], named: Option<&str>) -> Option<&'a Card> {
    if let Some(named) = named.map(|named| named.trim().to_lowercase()).filter(|named| !named.is_empty()) {
        // If it is not there, or two are called so, no other is taken in its place: it was named to keep the
        // others free.
        let mut so_called = cards.iter().filter(|card| card.name.to_lowercase().contains(&named));
        return so_called.next().filter(|_| so_called.next().is_none());
    }
    let rank = |card: &Card| {
        let kind = match card.kind {
            CardKind::Separate => 2,
            CardKind::Apple => 1,
            CardKind::BuiltIn => 0,
        };
        (kind, card.memory_mb)
    };
    // The first of those that are as good, and `max_by_key` gives the last.
    cards.iter().rev().max_by_key(|card| rank(card))
}

/// What to say of voices that need so much of a card's memory.
pub fn suits(cards: &[Card], memory_mb: u64) -> Suits {
    let Some(card) = pick(cards) else { return Suits::No(WhyNot::NoCard) };
    match (card.kind, card.memory_mb) {
        (_, Some(has_mb)) if has_mb < memory_mb => Suits::No(WhyNot::TooLittleMemory { has_mb }),
        (CardKind::Separate, Some(_)) => Suits::Well,
        _ => Suits::Perhaps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(number: u32, kind: CardKind, memory_mb: Option<u64>) -> Card {
        Card { number, name: format!("Card {number}"), kind, memory_mb, free_mb: None }
    }

    #[test]
    fn the_one_with_the_most_memory_of_its_own_is_taken() {
        let cards = [
            card(0, CardKind::BuiltIn, Some(48_000)),
            card(1, CardKind::Separate, Some(8_192)),
            card(2, CardKind::Separate, Some(24_576)),
            card(3, CardKind::Separate, Some(24_576)),
            card(4, CardKind::Separate, None),
        ];
        assert_eq!(pick_with(&cards, None).map(|card| card.number), Some(2));
        assert_eq!(pick_with(&cards, Some(" card 1 ")).map(|card| card.number), Some(1));
        assert_eq!(pick_with(&cards, Some("Card 9")), None, "one that was named is not replaced by another");
        assert_eq!(pick_with(&cards, Some("card")), None, "nor is the first of several that are called so");
        assert_eq!(pick_with(&cards, Some(" ")).map(|card| card.number), Some(2));
        assert_eq!(pick_with(&cards[..1], None).map(|card| card.number), Some(0));
        assert_eq!(pick_with(&[], None), None);
    }

    #[test]
    fn a_system_that_is_too_old_for_the_library_is_known_by_its_number() {
        for (version, too_old) in [
            ("13.0", true),
            ("13.2.1\n", true),
            ("13", true),
            ("13.3", false),
            ("14.0", false),
            ("26.1", false),
            ("", false),
        ] {
            assert_eq!(is_before_13_3(version), too_old, "{version:?}");
        }
    }

    #[test]
    fn without_the_program_it_says_so() {
        let parts =
            Parts { helper: "there-is-no-such-program".into(), library: "none".into(), drivers: None };
        assert!(ask(&parts).is_err());
        assert_eq!(look(&parts), Err(WhyNot::CannotStart));
    }

    #[test]
    fn what_is_said_goes_by_the_kind_of_card_and_its_memory() {
        for (kind, memory_mb, expected) in [
            (CardKind::Separate, Some(8_192), Suits::Well),
            (CardKind::Separate, Some(4_500), Suits::Well),
            (CardKind::Separate, None, Suits::Perhaps),
            (CardKind::BuiltIn, Some(16_000), Suits::Perhaps),
            (CardKind::Apple, Some(16_000), Suits::Perhaps),
            (CardKind::Apple, None, Suits::Perhaps),
            (CardKind::Separate, Some(4_096), Suits::No(WhyNot::TooLittleMemory { has_mb: 4_096 })),
            (CardKind::BuiltIn, Some(2_000), Suits::No(WhyNot::TooLittleMemory { has_mb: 2_000 })),
        ] {
            assert_eq!(suits(&[card(0, kind, memory_mb)], 4_500), expected, "{kind:?} {memory_mb:?}");
        }
        assert_eq!(suits(&[], 4_500), Suits::No(WhyNot::NoCard));
    }
}
