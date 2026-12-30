//! Secrets: made at random, handed out once, and known again by their digest.

use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq;

/// `N` random bytes, written out in hexadecimal.
pub fn random<const N: usize>() -> Result<String, getrandom::Error> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)?;
    Ok(hexadecimal(&bytes))
}

/// All that is kept of a secret. Whoever reads it cannot get in with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest([u8; 32]);

impl Digest {
    pub fn of(secret: &str) -> Self {
        Self(Sha256::digest(secret).into())
    }

    /// Takes as long for a digest that is nearly right as for one that is not.
    pub fn is_of(&self, secret: &str) -> bool {
        self.0.ct_eq(&Self::of(secret).0).into()
    }

    pub fn written(&self) -> String {
        hexadecimal(&self.0)
    }

    pub fn read(written: &str) -> Option<Self> {
        let mut bytes = [0; 32];
        if written.len() != 2 * bytes.len() || !written.is_ascii() {
            return None;
        }
        for (at, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(written.get(2 * at..2 * at + 2)?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(2 * bytes.len()), |mut written, byte| {
        // Writing to a string cannot fail.
        let _ = write!(written, "{byte:02x}");
        written
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_long_and_never_the_same() {
        let (one, other) = (random::<32>().unwrap(), random::<32>().unwrap());
        assert_eq!(one.len(), 64);
        assert!(one.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(one, other);
    }

    #[test]
    fn a_secret_is_known_again_by_its_digest_also_after_that_was_written_down() {
        let digest = Digest::of("open sesame");
        assert!(digest.is_of("open sesame"));
        assert!(!digest.is_of("open sesamf") && !digest.is_of(""));
        assert_eq!(Digest::read(&digest.written()), Some(digest.clone()));
        assert!(!digest.is_of(&digest.written()), "the digest does not open anything");
        for broken in ["", "12", &"g".repeat(64), &"\u{e9}".repeat(32)] {
            assert_eq!(Digest::read(broken), None, "{broken}");
        }
    }
}
