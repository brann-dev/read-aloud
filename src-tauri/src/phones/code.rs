//! The code a phone is let in with: shown on the computer's screen, good once and not for long.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use qrcode::QrCode;
use qrcode::types::{Color, QrError};

use super::secret;
use crate::contract::PhoneCode;

const GOOD_FOR: Duration = Duration::from_secs(10 * 60);
/// Whoever has the code before them gets it right the first time. This many wrong ones are
/// somebody who is trying.
const WRONG_TRIES: u32 = 5;
/// Light squares around the picture: a camera needs them to find it.
const MARGIN: usize = 4;
/// What stands before the secret in the address. The page looks for the same
/// (`src/phone/pairing.ts`).
const MARK: &str = "/#pair=";

#[derive(Debug)]
pub struct Code {
    secret: String,
    pub(super) good_until: Instant,
    wrong: u32,
}

impl Code {
    pub fn new(now: Instant) -> Result<Self, getrandom::Error> {
        Ok(Self { secret: secret::random::<16>()?, good_until: now + GOOD_FOR, wrong: 0 })
    }

    /// Whether it can still let anybody in.
    pub fn is_good(&self, now: Instant) -> bool {
        self.wrong < WRONG_TRIES && now < self.good_until
    }

    /// Whether this is the secret. After it was right the code is to be thrown away.
    pub fn try_with(&mut self, secret: &str, now: Instant) -> bool {
        let right = self.is_good(now) && secret::Digest::of(&self.secret).is_of(secret);
        if !right {
            self.wrong += 1;
        }
        right
    }

    /// The address to open on the phone. The secret stands after a `#`, which a browser keeps
    /// to itself: it is in no request and in no log.
    pub fn link(&self, address: &str) -> String {
        format!("{address}{MARK}{}", self.secret)
    }

    pub fn picture(&self, address: &str) -> Result<PhoneCode, QrError> {
        let code = QrCode::new(self.link(address))?;
        let width = code.width();
        let mut path = String::new();
        for (y, row) in code.to_colors().chunks(width).enumerate() {
            let mut x = 0;
            // One rectangle for a run of dark squares: seams would show between single ones.
            for run in row.chunk_by(|one, next| one == next) {
                if run[0] == Color::Dark {
                    let (left, top, length) = (x + MARGIN, y + MARGIN, run.len());
                    // Writing to a string cannot fail.
                    let _ = write!(path, "M{left} {top}h{length}v1h-{length}z");
                }
                x += run.len();
            }
        }
        Ok(PhoneCode { size: width + 2 * MARGIN, path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(now: Instant) -> (Code, String) {
        let code = Code::new(now).unwrap();
        let secret = code.secret.clone();
        (code, secret)
    }

    #[test]
    fn it_is_good_for_ten_minutes() {
        let now = Instant::now();
        let minutes = |minutes: u64| now + Duration::from_secs(60 * minutes);
        let (mut code, secret) = code(now);
        assert!(code.try_with(&secret, minutes(9)));
        assert!(!code.is_good(minutes(10)));
        assert!(!code.try_with(&secret, minutes(10)));
    }

    #[test]
    fn after_a_few_wrong_tries_the_right_one_does_not_help_either() {
        let now = Instant::now();
        let (mut code, secret) = code(now);
        for _ in 0..WRONG_TRIES - 1 {
            assert!(!code.try_with("0123", now));
        }
        assert!(code.is_good(now));
        assert!(!code.try_with("", now));
        assert!(!code.is_good(now));
        assert!(!code.try_with(&secret, now));
    }

    #[test]
    fn the_secret_is_in_the_part_of_the_address_that_is_never_sent() {
        let (code, secret) = code(Instant::now());
        assert_eq!(
            code.link("http://192.168.1.20:14350"),
            format!("http://192.168.1.20:14350/#pair={secret}")
        );
        assert!(include_str!("../../../src/phone/pairing.ts").contains("#pair="));
    }

    /// The picture as the path draws it, put back into squares and read against the squares
    /// that were asked for.
    #[test]
    fn the_picture_has_a_dark_square_wherever_the_code_has_one() {
        let (code, _) = code(Instant::now());
        let picture = code.picture("http://192.168.1.20:14350").unwrap();
        let mut dark = vec![vec![false; picture.size]; picture.size];
        for run in picture.path.split_terminator('z') {
            let (start, rest) = run.strip_prefix('M').unwrap().split_once('h').unwrap();
            let (left, top) = start.split_once(' ').unwrap();
            let (length, back) = rest.split_once("v1h-").unwrap();
            assert_eq!(length, back);
            let left: usize = left.parse().unwrap();
            let row = &mut dark[top.parse::<usize>().unwrap()];
            row[left..left + length.parse::<usize>().unwrap()].fill(true);
        }
        let wanted = QrCode::new(code.link("http://192.168.1.20:14350")).unwrap();
        assert_eq!(picture.size, wanted.width() + 2 * MARGIN);
        for (y, row) in dark.iter().enumerate() {
            for (x, is_dark) in row.iter().enumerate() {
                let inside = |at: usize| at.checked_sub(MARGIN).filter(|at| *at < wanted.width());
                let expected = inside(x).zip(inside(y)).is_some_and(|(x, y)| wanted[(x, y)] == Color::Dark);
                assert_eq!(*is_dark, expected, "at {x}, {y}");
            }
        }
    }
}
