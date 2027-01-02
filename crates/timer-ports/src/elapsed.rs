use std::thread;
use std::time::Duration;

use chrono::TimeDelta;

use crate::{Timeout, Wall};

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

    #[must_use]
    pub fn slept(self) -> Wall {
        thread::sleep(self.0);
        Wall::now()
    }
}

impl From<Duration> for Elapsed {
    fn from(span: Duration) -> Elapsed {
        Elapsed(span)
    }
}

impl From<Elapsed> for TimeDelta {
    fn from(span: Elapsed) -> TimeDelta {
        let whole = span.0.as_secs().saturating_mul(Elapsed::SECOND);
        TimeDelta::nanoseconds(0_i64.saturating_add_unsigned(whole.saturating_add(u64::from(span.0.subsec_nanos()))))
    }
}
