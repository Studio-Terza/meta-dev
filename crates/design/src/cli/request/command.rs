mod backtest;
mod crew;
mod hook;
mod ideals;
mod ingest;
mod levels;
mod scoped;

use std::path::PathBuf;

use console_ports::{Environment, Heard, Shown};
use file_ports::Files;
use newtype::Enumerated;
use store_ports::{Opens, Store};

use super::Ground;
use super::persistence::Persistence;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
use backtest::Backtest;
pub use crew::{Answer, Asked, Crew, Tape};
use hook::Hooked;
use ideals::Consolidate;
use ingest::Ingest;
use levels::Label;
use scoped::Scoped;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Ingest(Persistence),
    Hook(Hooked),
    Label(Label),
    Backtest(Backtest),
    Ideals(Consolidate),
    Scoped(Scoped),
}

impl Command {
    const INGEST: &'static str = "ingest";
    const DRY_RUN: &'static str = "--dry-run";
    const HOOK: &'static str = "hook";
    const SETTINGS: &'static str = "--settings";
    const LABEL: &'static str = "label";
    const BACKTEST: &'static str = "backtest";
    const IDEALS: &'static str = "ideals";
    const SCOPED: &'static str = "scoped";

    pub fn spoken(words: &[&str]) -> Result<Command, Failure> {
        match words {
            [Self::INGEST] => Ok(Command::Ingest(Persistence::File)),
            [Self::INGEST, Self::DRY_RUN] => Ok(Command::Ingest(Persistence::DryRun)),
            [Self::HOOK, Self::SETTINGS] => Ok(Command::Hook(Hooked::Settings)),
            [Self::HOOK, event] => Hooked::named(event).map(Command::Hook),
            [Self::LABEL, levels] => Ok(Command::Label(Label::new(PathBuf::from(levels)))),
            [Self::IDEALS, ideals] => Ok(Command::Ideals(Consolidate::new(PathBuf::from(ideals)))),
            [Self::SCOPED, ideals, log, cutoff, specs, pulls, slice, every, offset] => {
                Scoped::spoken([ideals, log, cutoff, specs, pulls, slice, every, offset]).map(Command::Scoped)
            }
            [Self::BACKTEST, levels, log, cutoff, pairs, slice, every, offset] => {
                Backtest::spoken([levels, log, cutoff, pairs, slice, every, offset]).map(Command::Backtest)
            }
            _ => Err(Failure::Usage),
        }
    }

    pub fn opened<O: Opens>(&self, path: PathBuf, opens: &O) -> O::Store {
        match self {
            Command::Ingest(persistence) => persistence.opened(path, opens),
            Command::Hook(_) | Command::Label(_) | Command::Backtest(_) | Command::Ideals(_) | Command::Scoped(_) => {
                Persistence::File.opened(path, opens)
            }
        }
    }

    pub fn heard(&self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
        match self {
            Command::Hook(Hooked::On(_)) => environment.input().map(Some).map_err(Failure::Deaf),
            Command::Ingest(_)
            | Command::Hook(Hooked::Settings)
            | Command::Label(_)
            | Command::Backtest(_)
            | Command::Ideals(_)
            | Command::Scoped(_) => Ok(None),
        }
    }

    pub fn written<F: Files + Clone, S: Store>(
        &self,
        heard: Option<&Heard>,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Uttered, Failure> {
        match self {
            Command::Ingest(_) => Ingest::read(ground.store(), &ground.transcripts())
                .map(|tally| Uttered::new(Shown::said(tally), Ok(Outcome::Ingested))),
            Command::Hook(hook) => hook.answered(heard, ground, tape),
            Command::Label(label) => label.answered(ground, tape),
            Command::Backtest(backtest) => backtest.answered(ground, tape),
            Command::Ideals(ideals) => ideals.answered(ground, tape),
            Command::Scoped(scoped) => scoped.answered(ground, tape),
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
