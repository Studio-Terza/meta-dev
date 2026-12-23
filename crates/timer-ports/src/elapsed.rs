use std::str::FromStr;
use std::time::Duration;

use newtype_derive::{Deserialize, Measure, Newtype};
use number_ports::Count;

#[derive(
    derive_more::Display, serde::Deserialize, Measure, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord,
)]
#[measure(saturating)]
#[display("{}", _0.as_secs_f64())]
#[serde(try_from = "Seconds")]
pub struct Elapsed(Duration);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Seconds(f64);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Minutes(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a number of seconds that spans time")]
pub struct Unspanned;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Micros,
    Seconds,
}

impl Elapsed {
    #[must_use]
    pub fn whole(self, unit: Unit) -> Count {
        let units = match unit {
            Unit::Micros => self.0.as_micros(),
            Unit::Seconds => u128::from(self.0.as_secs()),
        };
        match usize::try_from(units) {
            Ok(held) => Count::new(held),
            Err(_beyond) => Count::new(usize::MAX),
        }
    }
}

impl TryFrom<Seconds> for Elapsed {
    type Error = Unspanned;

    fn try_from(seconds: Seconds) -> Result<Elapsed, Unspanned> {
        Duration::try_from_secs_f64(seconds.0).map(Elapsed).map_err(|_unspanned| Unspanned)
    }
}

impl FromStr for Elapsed {
    type Err = Unspanned;

    fn from_str(seconds: &str) -> Result<Elapsed, Unspanned> {
        seconds.parse().map(Seconds).map_err(|_unread| Unspanned).and_then(Elapsed::try_from)
    }
}

impl From<Minutes> for Elapsed {
    fn from(minutes: Minutes) -> Elapsed {
        Elapsed(Duration::from_secs(u64::from(minutes.0) * 60))
    }
}

impl From<Duration> for Elapsed {
    fn from(span: Duration) -> Elapsed {
        Elapsed(span)
    }
}

impl From<Elapsed> for Duration {
    fn from(span: Elapsed) -> Duration {
        span.0
    }
}
