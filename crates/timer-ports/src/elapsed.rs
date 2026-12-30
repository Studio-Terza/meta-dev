use std::num::ParseFloatError;
use std::str::FromStr;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, TryFromFloatSecsError};

use chrono::{DateTime, OutOfRangeError, TimeDelta};
use grammar::Spelt;
use invariants::Ignoring;
use json_derive::Foreign;
use json_ports::{Ours, Provenance};
use serde::{Serialize, Serializer};

use crate::ignored::Ignored;
use crate::{Timeout, Wall};

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Elapsed(Duration);
}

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

#[derive(newtype_derive::Deserialize, newtype_derive::Display, Foreign, Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct ExactSeconds(f64);

impl ExactSeconds {
    #[must_use]
    pub fn began(self) -> Option<Wall> {
        let span = Duration::try_from_secs_f64(self.0).ignoring(Ignored::Unnamed)?;
        let since = TimeDelta::from_std(span).ignoring(Ignored::Unnamed)?;
        DateTime::UNIX_EPOCH.checked_add_signed(since).map(Wall::from)
    }
}

impl FromStr for ExactSeconds {
    type Err = ParseFloatError;

    fn from_str(text: &str) -> Result<ExactSeconds, ParseFloatError> {
        let Ok(lines) = String::lined(text);
        lines.into_iter().next().unwrap_or_default().parse().map(ExactSeconds)
    }
}

impl From<Elapsed> for ExactSeconds {
    fn from(span: Elapsed) -> ExactSeconds {
        ExactSeconds(span.0.as_secs_f64())
    }
}

impl TryFrom<ExactSeconds> for Elapsed {
    type Error = TryFromFloatSecsError;

    fn try_from(seconds: ExactSeconds) -> Result<Elapsed, TryFromFloatSecsError> {
        Duration::try_from_secs_f64(seconds.0).map(Elapsed)
    }
}

impl Elapsed {
    pub fn awaited<Sent>(self, sending: &Receiver<Sent>) -> Result<Sent, RecvTimeoutError> {
        sending.recv_timeout(self.0)
    }
}

impl Provenance for Elapsed {
    type Origin = Ours;
}

impl Serialize for Elapsed {
    fn serialize<Written: Serializer>(&self, written: Written) -> Result<Written::Ok, Written::Error> {
        written.serialize_u128(self.0.as_micros())
    }
}

impl From<Duration> for Elapsed {
    fn from(span: Duration) -> Elapsed {
        Elapsed(span)
    }
}

impl TryFrom<Elapsed> for TimeDelta {
    type Error = OutOfRangeError;

    fn try_from(span: Elapsed) -> Result<TimeDelta, OutOfRangeError> {
        TimeDelta::from_std(span.0)
    }
}
