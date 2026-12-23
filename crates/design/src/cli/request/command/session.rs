use claude_ports::{Opened, Session};
use dispatch_ports::Ran;
use file_ports::Text;
use machine::{Answerer, Driven, Ended, Played, Tape};
use machine_derive::State;
use timer_ports::Timeout;
use transcript_ports::Body;

use super::super::{Given, Ground};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawning {
    cap: Timeout,
    brief: Given,
    opened: Opened,
    said: Body,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Uttered, Failure>>, by = Spawning::sitting)]
struct Sitting {
    #[asks]
    session: Session,
    cap: Timeout,
}

impl Spawning {
    #[must_use]
    pub fn new(cap: Timeout, brief: Given, opened: Opened, said: Body) -> Spawning {
        Spawning { cap, brief, opened, said }
    }

    pub fn spawned<A: Answerer>(self, ground: &Ground, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        let Spawning { cap, brief, opened, said } = self;
        let session = Session {
            said: said.said(Text::clone),
            opened,
            brief: ground.resolved(&brief).at(|file| file),
            cap,
            directory: ground.workspace().at(|within| within),
        };
        Sitting { session, cap }.driven(tape)
    }

    fn sitting(Sitting { cap, .. }: Sitting, ran: Option<Ran>) -> Ended<Result<Uttered, Failure>> {
        Ended(match ran {
            Some(Ran::Succeeded(_printed)) => Ok(Uttered::silent(Ok(Outcome::Spawned))),
            Some(Ran::Overdue) => Err(Failure::Capped(cap)),
            Some(Ran::Failed(..)) | None => Err(Failure::Unspawned),
        })
    }
}
