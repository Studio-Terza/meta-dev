use std::time::Duration;

use crate::Timeout;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Elapsed(Duration);

#[derive(newtype_derive::Serialize, newtype_derive::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seconds(u64);

impl From<Elapsed> for Seconds {
    fn from(span: Elapsed) -> Seconds {
        Seconds(span.0.as_secs())
    }
}

impl From<Timeout> for Seconds {
    fn from(span: Timeout) -> Seconds {
        Seconds::from(Elapsed::from(span))
    }
}

impl Elapsed {
    const SECOND: u64 = 1_000_000_000;

    pub(crate) fn nanoseconds(self) -> u64 {
        self.0.as_secs().saturating_mul(Elapsed::SECOND).saturating_add(u64::from(self.0.subsec_nanos()))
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
