mod hook;
mod ingest;
mod wait;

use super::place::Place;

use console_ports::{Argument, Environment, Heard, Shown};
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
use hook::Hooked;
use ingest::Ingest;
use wait::Waiting;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Ingest(Persistence),
    Hook(Hooked),
    Wait(Waiting),
}

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[strum(serialize = "ingest")]
    Ingest,
    #[strum(serialize = "hook")]
    Hook,
    #[strum(serialize = "wait")]
    Wait,
    #[strum(serialize = "--dry-run")]
    DryRun,
    #[strum(serialize = "--install")]
    Install,
    #[strum(serialize = "--until")]
    Until,
    #[strum(serialize = "--for")]
    For,
}

impl Command {
    pub fn spoken(words: &[Argument]) -> Result<Command, Failure> {
        let heard: Vec<Option<Word>> = words.iter().map(Word::heard).collect();
        match (heard.as_slice(), words) {
            ([Some(Word::Ingest)], _) => Ok(Command::Ingest(Persistence::File)),
            ([Some(Word::Ingest), Some(Word::DryRun)], _) => Ok(Command::Ingest(Persistence::DryRun)),
            ([Some(Word::Hook), Some(Word::Install)], _) => Ok(Command::Hook(Hooked::Install)),
            ([Some(Word::Wait), Some(Word::Until), _], [_, _, at]) => {
                at.text().and_then(Wall::read).map(Waiting::Until).map(Command::Wait).ok_or(Failure::Usage)
            }
            ([Some(Word::Wait), Some(Word::For), _], [_, _, span]) => {
                let timeout = span.text().and_then(Span::read).map(|read| Timeout::new(read.seconds()));
                timeout.map(Waiting::For).map(Command::Wait).ok_or(Failure::Usage)
            }
            ([Some(Word::Hook), None], [_, event]) => Hooked::named(event).map(Command::Hook),
            _ => Err(Failure::Usage),
        }
    }

    pub fn opened<O: Opens>(self, path: Place, opens: &O) -> O::Store {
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

impl Word {
    fn heard(spoken: &Argument) -> Option<Word> {
        Word::VARIANTS.iter().find(|known| spoken == <&str>::from(**known)).copied()
    }
}

impl Hooked {
    fn named(event: &Argument) -> Result<Hooked, Failure> {
        HookEvent::VARIANTS
            .iter()
            .find(|known| event == <&str>::from(**known))
            .map(|known| Hooked::On(*known))
            .ok_or(Failure::Usage)
    }
}
