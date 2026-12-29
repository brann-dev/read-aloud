//! How fast a voice speaks.

use serde::{Serialize, Serializer};

/// One of the speeds the app offers. Kept in hundredths, so that two of them are equal or
/// they are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed(u16);

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("there is no speed {0}: it is one of 0.8, 1, 1.2, 1.5, 1.75 and 2")]
pub struct NoSuchSpeed(pub f64);

impl Speed {
    pub const NORMAL: Self = Self(100);
    pub const ALL: [Self; 6] = [Self(80), Self::NORMAL, Self(120), Self(150), Self(175), Self(200)];

    /// How many times faster than normal.
    pub fn factor(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    /// How long something takes at this speed that takes `ms` at normal speed.
    pub fn shorten(self, ms: u32) -> u32 {
        u32::try_from(u64::from(ms) * 100 / u64::from(self.0)).unwrap_or(u32::MAX)
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self::NORMAL
    }
}

impl TryFrom<f64> for Speed {
    type Error = NoSuchSpeed;

    fn try_from(factor: f64) -> Result<Self, NoSuchSpeed> {
        let near = |speed: &Self| (speed.factor() - factor).abs() < 0.001;
        Self::ALL.into_iter().find(near).ok_or(NoSuchSpeed(factor))
    }
}

impl std::fmt::Display for Speed {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.factor().fmt(to)
    }
}

/// Written as its factor, for example 1.5.
impl Serialize for Speed {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_f64(self.factor())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_speed_is_found_by_the_number_that_is_written_for_it() {
        for speed in Speed::ALL {
            let written = serde_json::to_string(&speed).unwrap();
            assert_eq!(Speed::try_from(written.parse::<f64>().unwrap()), Ok(speed), "{written}");
        }
        assert_eq!(serde_json::to_string(&Speed(120)).unwrap(), "1.2");
        assert_eq!(Speed::try_from(1.0), Ok(Speed::NORMAL));
    }

    #[test]
    fn a_speed_that_is_not_offered_is_refused() {
        for factor in [0.0, -1.0, 1.3, 3.0, f64::NAN, f64::INFINITY] {
            assert!(Speed::try_from(factor).is_err(), "{factor}");
        }
    }

    #[test]
    fn faster_takes_less_time() {
        assert_eq!(Speed(200).shorten(1000), 500);
        assert_eq!(Speed(80).shorten(1000), 1250);
        assert_eq!(Speed::NORMAL.shorten(777), 777);
    }
}
