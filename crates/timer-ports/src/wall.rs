use std::fmt;
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use grammar::{Unread, Whole};
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::{Deserialize, Newtype, Parsed};

use crate::Elapsed;

#[derive(Newtype, Parsed, Foreign, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wall(i64);

#[derive(Newtype, Deserialize, Foreign, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timeout(u32);

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    #[regex("[0-9]+s", |span| Timeout::counted(span.slice(), 1))]
    #[regex("[0-9]+m", |span| Timeout::counted(span.slice(), 60))]
    #[regex("[0-9]+h", |span| Timeout::counted(span.slice(), 60 * 60))]
    Seconds(Timeout),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Deadline(Wall);

#[derive(Debug, thiserror::Error)]
#[error("not an RFC 3339 time")]
pub struct Unstamped;

impl Timeout {
    fn counted(slice: &str, unit: u32) -> Option<Timeout> {
        let digits = slice.get(..slice.len().saturating_sub(1))?.chars().map(|digit| digit.to_digit(10));
        let read = digits.reduce(|read, digit| read?.checked_mul(10)?.checked_add(digit?));
        read.flatten()?.checked_mul(unit).map(Timeout)
    }
}

impl FromStr for Timeout {
    type Err = Unread;

    fn from_str(text: &str) -> Result<Timeout, Unread> {
        let seconds =
            Whole::lexed(text).ok_or(Unread)?.into_iter().map(|Span::Seconds(Timeout(seconds))| Some(seconds));
        seconds.reduce(|sum, next| sum?.checked_add(next?)).flatten().map(Timeout).ok_or(Unread)
    }
}

impl Wall {
    const CLOCK: fn() -> SystemTime = SystemTime::now;

    #[must_use]
    pub fn now() -> Wall {
        Wall::from(Wall::CLOCK())
    }

    #[must_use]
    pub fn since(self, earlier: Wall) -> Elapsed {
        Elapsed::from(Duration::from_nanos(self.max(earlier).0.abs_diff(earlier.0)))
    }

    #[must_use]
    pub fn after(self, span: Elapsed) -> Wall {
        self.at().checked_add_signed(TimeDelta::from(span)).map_or(Wall(i64::MAX), Wall::from)
    }

    fn at(self) -> DateTime<Utc> {
        DateTime::from_timestamp_nanos(self.0)
    }
}

impl fmt::Display for Wall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.at().to_rfc3339_opts(SecondsFormat::AutoSi, true))
    }
}

impl FromStr for Wall {
    type Err = Unstamped;

    fn from_str(text: &str) -> Result<Wall, Unstamped> {
        let read = DateTime::parse_from_rfc3339(text).map_err(|_unread| Unstamped)?;
        Ok(Wall::from(read.to_utc()))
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

impl From<u32> for Timeout {
    fn from(seconds: u32) -> Timeout {
        Timeout(seconds)
    }
}

impl From<Timeout> for Elapsed {
    fn from(timeout: Timeout) -> Elapsed {
        Elapsed::from(Duration::from_secs(u64::from(timeout.0)))
    }
}

impl Deadline {
    #[must_use]
    pub fn after(start: Wall, timeout: Timeout) -> Deadline {
        Deadline(start.after(Elapsed::from(timeout)))
    }

    #[must_use]
    pub fn left(self, now: Wall) -> Elapsed {
        self.0.since(now)
    }

    #[must_use]
    pub fn slice(self, now: Wall, slice: Elapsed) -> Option<Elapsed> {
        (now < self.0).then(|| self.left(now).min(slice))
    }
}
