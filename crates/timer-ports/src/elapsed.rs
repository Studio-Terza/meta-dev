use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use chrono::{OutOfRangeError, TimeDelta};
use json_ports::{Ours, Provenance};
use serde::{Serialize, Serializer};

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Elapsed(Duration);
}

impl Elapsed {
    #[must_use]
    pub fn seconds(self) -> u64 {
        self.0.as_secs()
    }

    #[must_use]
    pub fn exact_seconds(self) -> f64 {
        self.0.as_secs_f64()
    }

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
