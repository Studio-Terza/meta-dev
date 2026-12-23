use std::str::FromStr;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, ParseError, SecondsFormat, TimeDelta, Utc};
use file_ports::Moment;
use invariants::Ignoring;
use newtype_derive::{Arbitrary, Deserialize, Display, Newtype, Parsed};
use port_derive::Ask;

use crate::Elapsed;
use crate::ignored::Ignored;

#[derive(
    Newtype, Arbitrary, derive_more::Display, Parsed, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord,
)]
#[display("{}", DateTime::<Utc>::from(*self).to_rfc3339_opts(SecondsFormat::AutoSi, true))]
pub struct Wall(i64);

#[derive(Newtype, Arbitrary, Deserialize, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timeout(u32);

impl Timeout {
    #[must_use]
    pub fn longest() -> Timeout {
        Timeout(u32::MAX)
    }
}

#[derive(Newtype, Arbitrary, Deserialize, Display, Ask, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[ask(Answer = Wall)]
pub struct Pause(u32);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Deadline(Wall);

#[derive(Debug, thiserror::Error)]
#[error("not an RFC 3339 time: {0}")]
pub struct Unstamped(ParseError);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Pending,
    Passed,
}

impl Wall {
    #[must_use]
    pub fn now() -> Wall {
        Wall::from(SystemTime::now())
    }

    #[must_use]
    pub fn since(self, earlier: Wall) -> Elapsed {
        let [late, early] = [self, earlier].map(DateTime::<Utc>::from);
        Elapsed::from((late - early).to_std().ignoring(Ignored::Reversed).unwrap_or_default())
    }

    #[must_use]
    pub fn after(self, span: Elapsed) -> Wall {
        let delta = TimeDelta::from_std(span.into()).ignoring(Ignored::Unbounded);
        let later = delta.and_then(|ahead| DateTime::<Utc>::from(self).checked_add_signed(ahead));
        Wall::from(later.unwrap_or(DateTime::<Utc>::MAX_UTC))
    }
}

impl From<Wall> for DateTime<Utc> {
    fn from(wall: Wall) -> DateTime<Utc> {
        DateTime::from_timestamp_nanos(wall.0)
    }
}

impl FromStr for Wall {
    type Err = Unstamped;

    fn from_str(text: &str) -> Result<Wall, Unstamped> {
        DateTime::parse_from_rfc3339(text).map(|at| Wall::from(at.to_utc())).map_err(Unstamped)
    }
}

impl From<DateTime<Utc>> for Wall {
    fn from(at: DateTime<Utc>) -> Wall {
        Wall(at.timestamp_nanos_opt().unwrap_or(i64::MAX))
    }
}

impl From<SystemTime> for Wall {
    fn from(time: SystemTime) -> Wall {
        Wall::from(DateTime::<Utc>::from(time))
    }
}

impl From<Moment> for Wall {
    fn from(moment: Moment) -> Wall {
        Wall::from(SystemTime::from(moment))
    }
}

impl From<Wall> for Moment {
    fn from(wall: Wall) -> Moment {
        Moment::from(SystemTime::from(DateTime::<Utc>::from(wall)))
    }
}

impl From<Timeout> for Elapsed {
    fn from(timeout: Timeout) -> Elapsed {
        Elapsed::from(Duration::from_secs(u64::from(timeout.0)))
    }
}

impl Pause {
    #[must_use]
    pub fn within(left: Elapsed, slice: Timeout) -> Pause {
        match u32::try_from(Duration::from(left).as_secs()) {
            Ok(seconds) => Pause(seconds.clamp(1, slice.0)),
            Err(_beyond) => Pause(slice.0),
        }
    }
}

impl From<Pause> for Duration {
    fn from(pause: Pause) -> Duration {
        Duration::from_secs(u64::from(pause.0))
    }
}

impl Due {
    #[must_use]
    pub fn within(since: Elapsed, timeout: Timeout) -> Due {
        if since < Elapsed::from(timeout) { Due::Pending } else { Due::Passed }
    }
}

impl Deadline {
    #[must_use]
    pub fn after(start: Wall, timeout: Timeout) -> Deadline {
        Deadline(start.after(Elapsed::from(timeout)))
    }

    #[must_use]
    pub fn due(self, now: Wall) -> Due {
        if now < self.0 { Due::Pending } else { Due::Passed }
    }

    #[must_use]
    pub fn left(self, now: Wall) -> Elapsed {
        self.0.since(now)
    }

    #[must_use]
    pub fn slice(self, now: Wall, slice: Timeout) -> Option<Elapsed> {
        match self.due(now) {
            Due::Pending => Some(self.left(now).min(Elapsed::from(slice))),
            Due::Passed => None,
        }
    }
}
