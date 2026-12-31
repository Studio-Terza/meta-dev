use claude_ports::{Opened, Session};
use console_ports::Shown;
use dispatch_ports::Ran;
use file_ports::Location;
use machine::{Edge, Ended, State};
use machine_derive::Asking;
use timer_ports::Timeout;
use transcript_ports::Body;

use super::super::Ground;
use crate::cli::failure::Failure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawning {
    cap: Timeout,
    brief: Location,
    opened: Opened,
    said: Body,
}

#[derive(Asking, Debug)]
pub struct Sitting {
    #[asks]
    session: Session,
    cap: Timeout,
}

impl Spawning {
    #[must_use]
    pub fn new(cap: Timeout, brief: Location, opened: Opened, said: Body) -> Spawning {
        Spawning { cap, brief, opened, said }
    }
}

impl Edge<&Ground> for Spawning {
    type Next = Sitting;

    fn take(self, ground: &Ground) -> Sitting {
        let Spawning { cap, brief, opened, said } = self;
        Sitting { session: ground.session(&said, opened, &brief, cap), cap }
    }
}

impl State for Sitting {
    type Next = Ended<Result<Shown, Failure>>;

    fn next(self, ran: Self::Answer) -> Ended<Result<Shown, Failure>> {
        Ended::new(match ran {
            Some(Ran::Succeeded(_printed)) => Ok(Shown::default()),
            Some(Ran::Overdue) => Err(Failure::Capped(self.cap)),
            Some(Ran::Failed(..)) | None => Err(Failure::Unspawned),
        })
    }
}
