use std::fmt;
use std::time::Duration;

use console_ports::Shown;
use invariants::Ignoring;
use newtype::Wrapping;
use timer_ports::{Deadline, Due, Elapsed, Pause, Timeout, Wall};

use super::crew::{Asked, Tape};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    Until(Wall),
    For(Timeout),
}

#[derive(Clone, Copy, Debug)]
struct Watch {
    deadline: Deadline,
    told: Wall,
}

#[derive(Clone, Copy, Debug)]
struct Left(Elapsed);

#[derive(Clone, Copy, Debug)]
struct Waited(Elapsed);

impl Waiting {
    pub fn waited(self, tape: &Tape<'_>) -> Result<Uttered, Failure> {
        let start = tape.now();
        let deadline = match self {
            Waiting::Until(wall) => Deadline::new(wall),
            Waiting::For(span) => Deadline::after(start, span),
        };
        let ended = Watch { deadline, told: start }.watched(tape)?;
        Ok(Uttered::new(Shown::said(format_args!("{}\n", Waited(ended.since(start)))), Ok(Outcome::Waited)))
    }
}

impl Watch {
    const SLICE: u32 = 60;
    const PROGRESS: Timeout = Timeout::new(20 * 60);

    fn watched(self, tape: &Tape<'_>) -> Result<Wall, Asked> {
        let now = tape.now();
        match self.deadline.due(now) {
            Due::Passed => Ok(now),
            Due::Pending => {
                let left = self.deadline.into_inner().since(now);
                let told = match Deadline::new(self.told).due(now) {
                    Due::Passed => tape.said(Shown::said(Left(left)))?.after(Elapsed::from(Self::PROGRESS)),
                    Due::Pending => self.told,
                };
                let seconds = Duration::from(left).as_secs().clamp(1, u64::from(Self::SLICE));
                tape.paused(Pause::new(u32::try_from(seconds).ignoring(Ignored::Unsliced).unwrap_or(Self::SLICE)))?;
                Watch { told, ..self }.watched(tape)
            }
        }
    }
}

impl fmt::Display for Left {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "waiting: {}s left", Duration::from(self.0).as_secs())
    }
}

impl fmt::Display for Waited {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "waited {}s; the deadline has passed", Duration::from(self.0).as_secs())
    }
}
