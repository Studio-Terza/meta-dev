use std::fmt;
use std::time::Duration;

use console_ports::Shown;
use invariants::Ignoring;
use machine::{Driven, Ended, Next, Played, Say, State, Tape};
use newtype::Wrapping;
use timer_ports::{Deadline, Due, Elapsed, Pause, Timeout, Wall};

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
    start: Wall,
}

#[derive(Next, Debug)]
enum Watched {
    Passed(Ended<Result<Uttered, Failure>>),
    Telling(Telling),
    Pausing(Pausing),
}

#[derive(State, Debug)]
#[state(to = Pausing, by = Telling::told)]
struct Telling {
    #[asks]
    said: Say,
    pause: Pause,
    watch: Watch,
}

#[derive(State, Debug)]
#[state(to = Watched, by = Pausing::paused)]
struct Pausing {
    #[asks]
    pause: Pause,
    watch: Watch,
}

#[derive(Clone, Copy, Debug)]
struct Left(Elapsed);

#[derive(Clone, Copy, Debug)]
struct Waited(Elapsed);

impl Waiting {
    pub fn waited(self, tape: Tape<'_>) -> Played<Result<Uttered, Failure>> {
        let start = tape.now();
        let deadline = match self {
            Waiting::Until(wall) => Deadline::new(wall),
            Waiting::For(span) => Deadline::after(start, span),
        };
        Watch { deadline, told: start, start }.watched(start).driven(tape)
    }
}

impl Watch {
    const SLICE: u32 = 60;
    const PROGRESS: Timeout = Timeout::new(20 * 60);

    fn watched(self, now: Wall) -> Watched {
        match self.deadline.due(now) {
            Due::Passed => {
                let said = Shown::said(format_args!("{}\n", Waited(now.since(self.start))));
                Watched::Passed(Ended(Ok(Uttered::new(said, Ok(Outcome::Waited)))))
            }
            Due::Pending => {
                let left = self.deadline.into_inner().since(now);
                let seconds = Duration::from(left).as_secs().clamp(1, u64::from(Self::SLICE));
                let pause = Pause::new(u32::try_from(seconds).ignoring(Ignored::Unsliced).unwrap_or(Self::SLICE));
                match Deadline::new(self.told).due(now) {
                    Due::Passed => Watched::Telling(Telling { said: Say(Shown::said(Left(left))), pause, watch: self }),
                    Due::Pending => Watched::Pausing(Pausing { pause, watch: self }),
                }
            }
        }
    }
}

impl Telling {
    fn told(self, now: Wall) -> Pausing {
        Pausing { pause: self.pause, watch: Watch { told: now.after(Elapsed::from(Watch::PROGRESS)), ..self.watch } }
    }
}

impl Pausing {
    fn paused(self, now: Wall) -> Watched {
        self.watch.watched(now)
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
