mod consolidate;
mod emit;
mod hook;
mod ingest;
mod ledger;
mod memory;
mod planting;
mod recall;
mod reconciling;
mod wait;

use console_ports::{Argument, Environment, Heard};
use grammar::Grammar;
use grammar::span::Span;
use machine::{Answerer, Driven, Ended, Played, Tape};
use newtype::Enumerated;
use timer_ports::{Timeout, Wall};

use super::Ground;
use super::persistence::Persistence;
use crate::cli::built::Built;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
use consolidate::Consolidate;
use design_messages::Day;
use hook::Hooked;
pub use ingest::Ingest;
use ingest::Told;
use invariants::Ignoring;
use ledger::Spending;
use memory::Remember;
use planting::Plant;
use recall::{Arm, Recall, Slice};

use super::ignored::Ignored;
use reconciling::Reconciling;
use wait::Waiting;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Ingest(Persistence),
    Ledger(Option<Day>),
    Recall(Recall),
    Plant,
    Remember,
    Consolidate,
    Hook(Hooked),
    Wait(Waiting),
    Reconcile(Persistence),
    Version,
}

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[strum(serialize = "ingest")]
    Ingest,
    #[strum(serialize = "ledger")]
    Ledger,
    #[strum(serialize = "--day")]
    Day,
    #[strum(serialize = "recall")]
    Recall,
    #[strum(serialize = "--check")]
    Check,
    #[strum(serialize = "--fresh")]
    Fresh,
    #[strum(serialize = "tree")]
    Tree,
    #[strum(serialize = "memory")]
    Memory,
    #[strum(serialize = "consolidate")]
    Consolidate,
    #[strum(serialize = "hook")]
    Hook,
    #[strum(serialize = "wait")]
    Wait,
    #[strum(serialize = "reconcile")]
    Reconcile,
    #[strum(serialize = "version")]
    Version,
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
            ([Some(Word::Ledger)], _) => Ok(Command::Ledger(None)),
            ([Some(Word::Ledger), Some(Word::Day), None], [_, _, day]) => {
                let dated = day.text().and_then(|text| Day::try_new(text.to_owned()).ignoring(Ignored::Undated));
                dated.map(|read| Command::Ledger(Some(read))).ok_or(Failure::Usage)
            }
            ([Some(Word::Recall)], _) => {
                Ok(Command::Recall(Recall::Measured { slice: Slice::Tune, arm: Arm::Incumbent }))
            }
            ([Some(Word::Recall), Some(Word::Check)], _) => Ok(Command::Recall(Recall::Checked)),
            ([Some(Word::Recall), Some(Word::Consolidate)], _) => {
                Ok(Command::Recall(Recall::Measured { slice: Slice::Tune, arm: Arm::Consolidated }))
            }
            ([Some(Word::Recall), Some(Word::Fresh)], _) => {
                Ok(Command::Recall(Recall::Measured { slice: Slice::Fresh, arm: Arm::Incumbent }))
            }
            ([Some(Word::Recall), Some(Word::Fresh), Some(Word::Consolidate)], _) => {
                Ok(Command::Recall(Recall::Measured { slice: Slice::Fresh, arm: Arm::Consolidated }))
            }
            ([Some(Word::Tree)], _) => Ok(Command::Plant),
            ([Some(Word::Memory)], _) => Ok(Command::Remember),
            ([Some(Word::Consolidate)], _) => Ok(Command::Consolidate),
            ([Some(Word::Hook), Some(Word::Install)], _) => Ok(Command::Hook(Hooked::Install)),
            ([Some(Word::Reconcile)], _) => Ok(Command::Reconcile(Persistence::File)),
            ([Some(Word::Reconcile), Some(Word::DryRun)], _) => Ok(Command::Reconcile(Persistence::DryRun)),
            ([Some(Word::Version)], _) => Ok(Command::Version),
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

    pub fn heard(self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
        match self {
            Command::Hook(Hooked::On(_)) => environment.input().map(Some).map_err(Failure::Deaf),
            Command::Ingest(_)
            | Command::Ledger(_)
            | Command::Recall(_)
            | Command::Plant
            | Command::Remember
            | Command::Consolidate
            | Command::Hook(Hooked::Install)
            | Command::Wait(_)
            | Command::Reconcile(_)
            | Command::Version => Ok(None),
        }
    }

    pub fn written<A: Answerer>(
        self,
        heard: Option<&Heard>,
        ground: &Ground,
        built: Built,
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        match self {
            Command::Ingest(persistence) => Ingest::begun(ground, persistence, Told(Outcome::Ingested)).driven(tape),
            Command::Ledger(day) => Spending::begun(ground, day).driven(tape),
            Command::Recall(recall) => match recall.begun(ground) {
                Ok(recalling) => recalling.driven(tape),
                Err(failure) => Ended(Err(failure)).driven(tape),
            },
            Command::Plant => Plant::begun(ground).driven(tape),
            Command::Remember => Remember::begun(ground).driven(tape),
            Command::Consolidate => Consolidate::begun(ground).driven(tape),
            Command::Hook(hook) => hook.answered(heard, ground, tape),
            Command::Wait(waiting) => waiting.waited(tape),
            Command::Reconcile(persistence) => Reconciling::planned(ground, persistence, tape),
            Command::Version => Ended(built.uttered()).driven(tape),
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
