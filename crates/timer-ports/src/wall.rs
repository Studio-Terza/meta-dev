use std::fmt;
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use grammar::{Spelt, Unread, Whole};
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::{Arbitrary, Deserialize, Newtype, Parsed};
use port_derive::{Ask, Op};

use crate::Elapsed;
use crate::ignored::Ignored;

#[derive(Newtype, Arbitrary, Parsed, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wall(i64);

#[derive(Newtype, Arbitrary, Deserialize, Foreign, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timeout(u32);

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    #[regex("[0-9]+s", |span| Timeout::counted(span.slice(), 1))]
    #[regex("[0-9]+m", |span| Timeout::counted(span.slice(), 60))]
    #[regex("[0-9]+h", |span| Timeout::counted(span.slice(), 60 * 60))]
    Seconds(Timeout),
}

#[derive(Newtype, Arbitrary, Deserialize, Op, Ask, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[ask(Answer = Wall)]
pub struct Pause(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Deadline(Wall);

#[derive(Debug, thiserror::Error)]
#[error("not an RFC 3339 time")]
pub struct Unstamped;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Pending,
    Passed,
}

impl Timeout {
    pub const LONGEST: Timeout = Timeout(u32::MAX);

    fn counted(slice: &str, unit: u32) -> Option<Timeout> {
        let digits = slice.get(..slice.len().saturating_sub(1))?;
        u32::spelled(digits)?.checked_mul(unit).map(Timeout)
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

impl Pause {
    const LONGEST: u32 = 60;

    #[must_use]
    pub fn within(left: Elapsed) -> Pause {
        let fits = |pause: &Pause| Elapsed::from(Duration::from(*pause)) <= left;
        (1..=Pause::LONGEST).rev().map(Pause).find(fits).unwrap_or(Pause(1))
    }
}

impl Wall {
    const CLOCK: fn() -> SystemTime = SystemTime::now;

    #[must_use]
    pub fn now() -> Wall {
        Wall::from(Wall::CLOCK())
    }

    #[must_use]
    pub fn from_seconds(seconds: f64) -> Option<Wall> {
        let span = Duration::try_from_secs_f64(seconds).ignoring(Ignored::Unnamed)?;
        let since = TimeDelta::from_std(span).ignoring(Ignored::Unnamed)?;
        DateTime::UNIX_EPOCH.checked_add_signed(since).map(Wall::from)
    }

    #[must_use]
    pub fn since(self, earlier: Wall) -> Elapsed {
        Elapsed::from((self.at() - earlier.at()).to_std().ignoring(Ignored::Reversed).unwrap_or_default())
    }

    #[must_use]
    pub fn after(self, span: Elapsed) -> Wall {
        let delta = TimeDelta::try_from(span).ignoring(Ignored::Unbounded);
        let later = delta.and_then(|ahead| self.at().checked_add_signed(ahead));
        later.map_or(Wall(i64::MAX), Wall::from)
    }

    #[must_use]
    pub fn before(self, span: Elapsed) -> Wall {
        let delta = TimeDelta::try_from(span).ignoring(Ignored::Unbounded);
        let earlier = delta.and_then(|behind| self.at().checked_sub_signed(behind));
        earlier.map_or(Wall(i64::MIN), Wall::from)
    }

    #[must_use]
    pub fn read(text: &str) -> Option<Wall> {
        DateTime::parse_from_rfc3339(text).ignoring(Ignored::Unstamped).map(|at| Wall::from(at.to_utc()))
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
        Wall::read(text).ok_or(Unstamped)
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

impl From<Wall> for SystemTime {
    fn from(wall: Wall) -> SystemTime {
        SystemTime::from(wall.at())
    }
}

impl From<Wall> for Deadline {
    fn from(at: Wall) -> Deadline {
        Deadline(at)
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

impl From<Pause> for Duration {
    fn from(pause: Pause) -> Duration {
        Duration::from_secs(u64::from(pause.0))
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
