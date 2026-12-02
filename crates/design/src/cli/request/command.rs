mod crew;
mod hook;
mod ingest;
mod wait;

use std::path::PathBuf;

use console_ports::{Environment, Heard, Shown};
use file_ports::Files;
use grammar::Grammar;
use grammar::span::Span;
use machine::{Driven, Ended, Played, Tape};
use newtype::Enumerated;
use store_ports::{Opens, Store};
use timer_ports::{Timeout, Wall};

use super::Ground;
use super::persistence::Persistence;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
pub use crew::Crew;
use hook::Hooked;
use ingest::Ingest;
use wait::Waiting;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Ingest(Persistence),
    Hook(Hooked),
    Wait(Waiting),
}

impl Command {
    const INGEST: &'static str = "ingest";
    const DRY_RUN: &'static str = "--dry-run";
    const HOOK: &'static str = "hook";
    const INSTALL: &'static str = "--install";
    const WAIT: &'static str = "wait";
    const UNTIL: &'static str = "--until";
    const FOR: &'static str = "--for";

    pub fn spoken(words: &[&str]) -> Result<Command, Failure> {
        match words {
            [Self::INGEST] => Ok(Command::Ingest(Persistence::File)),
            [Self::INGEST, Self::DRY_RUN] => Ok(Command::Ingest(Persistence::DryRun)),
            [Self::HOOK, Self::INSTALL] => Ok(Command::Hook(Hooked::Install)),
            [Self::WAIT, Self::UNTIL, at] => {
                Wall::read(at).map(Waiting::Until).map(Command::Wait).ok_or(Failure::Usage)
            }
            [Self::WAIT, Self::FOR, span] => {
                let timeout = Span::read(span).map(|read| Timeout::new(read.seconds()));
                timeout.map(Waiting::For).map(Command::Wait).ok_or(Failure::Usage)
            }
            [Self::HOOK, event] => Hooked::named(event).map(Command::Hook),
            _ => Err(Failure::Usage),
        }
    }

    pub fn opened<O: Opens>(self, path: PathBuf, opens: &O) -> O::Store {
        match self {
            Command::Ingest(persistence) => persistence.opened(path, opens),
            Command::Hook(_) => Persistence::File.opened(path, opens),
            Command::Wait(_) => Persistence::DryRun.opened(path, opens),
        }
    }

    pub fn heard(self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
        match self {
            Command::Hook(Hooked::On(_)) => environment.input().map(Some).map_err(Failure::Deaf),
            Command::Ingest(_) | Command::Hook(Hooked::Install) | Command::Wait(_) => Ok(None),
        }
    }

    pub fn written<F: Files + Clone, S: Store>(
        self,
        heard: Option<&Heard>,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Uttered, Failure>> {
        match self {
            Command::Ingest(_) => {
                let ingested = Ingest::read(ground.store(), &ground.transcripts())
                    .map(|tally| Uttered::new(Shown::said(tally), Ok(Outcome::Ingested)));
                Ended(ingested).driven(tape)
            }
            Command::Hook(hook) => hook.answered(heard, ground, tape),
            Command::Wait(waiting) => waiting.waited(tape),
        }
    }
}

impl Hooked {
    fn named(event: &str) -> Result<Hooked, Failure> {
        HookEvent::VARIANTS
            .iter()
            .find(|known| <&str>::from(**known) == event)
            .map(|known| Hooked::On(*known))
            .ok_or(Failure::Usage)
    }
}
