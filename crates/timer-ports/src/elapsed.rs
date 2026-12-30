use std::str::FromStr;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, TryFromFloatSecsError};

use chrono::{DateTime, OutOfRangeError, TimeDelta};
use invariants::Ignoring;
use json_derive::Foreign;
use json_ports::{Format, Json, JsonFailure, Ours, Provenance};
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser};

use crate::ignored::Ignored;
use crate::{Timeout, Wall};

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Elapsed(Duration);
}

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Milliseconds(Duration);
}

impl Milliseconds {
    #[must_use]
    pub fn less(self, other: Milliseconds) -> Milliseconds {
        Milliseconds(self.0.saturating_sub(other.0))
    }
}

impl Provenance for Milliseconds {
    type Origin = Ours;
}

impl Serialize for Milliseconds {
    fn serialize<Written: Serializer>(&self, written: Written) -> Result<Written::Ok, Written::Error> {
        u64::try_from(self.0.as_millis()).map_err(ser::Error::custom)?.serialize(written)
    }
}

impl<'de> Deserialize<'de> for Milliseconds {
    fn deserialize<Reader: Deserializer<'de>>(reader: Reader) -> Result<Milliseconds, Reader::Error> {
        u64::deserialize(reader).map(Duration::from_millis).map(Milliseconds)
    }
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
    type Err = JsonFailure;

    fn from_str(text: &str) -> Result<ExactSeconds, JsonFailure> {
        Json::read(text)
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
