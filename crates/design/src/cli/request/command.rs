mod emit;
mod finding;
mod harness;
mod hook;
mod ingest;
mod ledger;
mod memory;
mod planting;
mod recall;
mod reconciling;
mod session;
mod wait;

use cargo_ports::Built;
use console_ports::{Argument, Environment, Shown};
use file_ports::{Joint, Location, Text};
use grammar::Grammar;
use grammar::span::Span;
use machine::{Answerer, Driven, Ended, Played, Tape};
use newtype::Wrapping;
use timer_ports::Wall;

use super::persistence::Persistence;
use super::{Given, Ground};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use design_messages::Day;
use finding::Found;
use hook::Hooked;
pub use ingest::Ingest;
use ingest::Told;
use invariants::Ignoring;
use ledger::Spending;
use memory::Remember;
use planting::{Plant, Rooting};
use recall::Recall;

use super::ignored::Ignored;
use claude_ports::Opened;
use reconciling::Reconciling;
use session::Spawning;
use transcript_ports::{Body, SessionId};
use wait::{Growing, Waiting};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Ingest(Persistence),
    Ledger(Option<Day>),
    Recall(Recall),
    Plant(Rooting),
    Remember,
    Hook(Hooked),
    Findings(Given),
    Wait(Waiting),
    Session(Spawning),
    Reconcile(Persistence),
    Version,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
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
    #[strum(serialize = "--measured")]
    Measured,
    #[strum(serialize = "tree")]
    Tree,
    #[strum(serialize = "memory")]
    Memory,
    #[strum(serialize = "hook")]
    Hook,
    #[strum(serialize = "findings")]
    Findings,
    #[strum(serialize = "wait")]
    Wait,
    #[strum(serialize = "session")]
    Session,
    #[strum(serialize = "--brief")]
    Brief,
    #[strum(serialize = "--fresh")]
    Fresh,
    #[strum(serialize = "--resume")]
    Resume,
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
    #[strum(serialize = "--log")]
    Log,
}

impl Command {
    pub fn spoken(words: &[Argument]) -> Result<Command, Failure> {
        let heard: Vec<Option<Word>> = words.iter().map(Argument::named).collect();
        match (heard.as_slice(), words) {
            ([Some(Word::Ingest)], _) => Ok(Command::Ingest(Persistence::File)),
            ([Some(Word::Ingest), Some(Word::DryRun)], _) => Ok(Command::Ingest(Persistence::DryRun)),
            ([Some(Word::Ledger)], _) => Ok(Command::Ledger(None)),
            ([Some(Word::Ledger), Some(Word::Day), None], [_, _, day]) => {
                let dated = Day::try_new(Text::told(day)).ignoring(Ignored::Undated);
                dated.map(|read| Command::Ledger(Some(read))).ok_or(Failure::Usage)
            }
            ([Some(Word::Recall)], _) => Ok(Command::Recall(Recall::Measured)),
            ([Some(Word::Recall), Some(Word::Check)], _) => Ok(Command::Recall(Recall::Checked)),
            ([Some(Word::Tree)], _) => Ok(Command::Plant(Rooting::Live)),
            ([Some(Word::Tree), Some(Word::Measured)], _) => Ok(Command::Plant(Rooting::Measured)),
            ([Some(Word::Memory)], _) => Ok(Command::Remember),
            ([Some(Word::Hook), Some(Word::Install)], _) => Ok(Command::Hook(Hooked::Install)),
            ([Some(Word::Reconcile)], _) => Ok(Command::Reconcile(Persistence::File)),
            ([Some(Word::Reconcile), Some(Word::DryRun)], _) => Ok(Command::Reconcile(Persistence::DryRun)),
            ([Some(Word::Version)], _) => Ok(Command::Version),
            ([Some(Word::Wait), Some(Word::Until), _], [_, _, at]) => {
                at.named::<Wall>().map(Waiting::Until).map(Command::Wait).ok_or(Failure::Usage)
            }
            ([Some(Word::Wait), Some(Word::For), _], [_, _, span]) => {
                let timeout = Span::read(&Text::told(span)).map(Span::timeout);
                timeout.map(Waiting::For).map(Command::Wait).ok_or(Failure::Usage)
            }
            ([Some(Word::Wait), Some(Word::For), _, Some(Word::Log), None], [_, _, span, _, log]) => {
                let timeout = Span::read(&Text::told(span)).map(Span::timeout);
                let watched = timeout.map(|bound| Growing::new(bound, Given::new(Location::from(log))));
                watched.map(Waiting::Growing).map(Command::Wait).ok_or(Failure::Usage)
            }
            (
                [Some(Word::Session), Some(Word::For), _, Some(Word::Brief), None, Some(opening), None, _],
                [_, _, span, _, brief, _, session, said],
            ) => {
                let timeout = Span::read(&Text::told(span)).map(Span::timeout);
                let appended = Given::new(Location::from(brief));
                let opened = Word::opened(*opening, session);
                let text = Body::try_new(Text::told(said)).ignoring(Ignored::Unspoken);
                let spoken = timeout.zip(opened).zip(text);
                let spawning = spoken.map(|((cap, how), told)| Spawning::new(cap, appended, how, told));
                spawning.map(Command::Session).ok_or(Failure::Usage)
            }
            ([Some(Word::Hook), None], [_, event]) => Hooked::named(event).map(Command::Hook),
            ([Some(Word::Findings), None], [_, file]) => Ok(Command::Findings(Given::new(Location::from(file)))),
            _ => Err(Failure::Usage),
        }
    }

    pub fn heard(self, environment: &impl Environment) -> Result<Option<Text>, Failure> {
        match self {
            Command::Hook(Hooked::On(_)) => environment.input().map(Some).map_err(Failure::Deaf),
            Command::Ingest(_)
            | Command::Ledger(_)
            | Command::Recall(_)
            | Command::Plant(_)
            | Command::Remember
            | Command::Hook(Hooked::Install)
            | Command::Findings(_)
            | Command::Wait(_)
            | Command::Session(_)
            | Command::Reconcile(_)
            | Command::Version => Ok(None),
        }
    }

    pub fn written<A: Answerer>(
        self,
        heard: Option<&Text>,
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
            Command::Plant(rooting) => Plant::begun(ground, rooting).driven(tape),
            Command::Remember => Remember::begun(ground).driven(tape),
            Command::Hook(hook) => hook.answered(heard, ground, tape),
            Command::Findings(given) => Found::begun(ground, &given).driven(tape),
            Command::Wait(waiting) => waiting.waited(ground, tape),
            Command::Session(spawning) => spawning.spawned(ground, tape),
            Command::Reconcile(persistence) => Reconciling::planned(ground, persistence, tape),
            Command::Version => {
                let versioned = |head| Uttered::new(Shown::said(Joint::Lines.joining([head])), Ok(Outcome::Versioned));
                Ended(built.taken().map(versioned).ok_or(Failure::Unversioned)).driven(tape)
            }
        }
    }
}

impl Word {
    fn opened(opening: Word, session: &Argument) -> Option<Opened> {
        let named = SessionId::try_new(Text::told(session)).ignoring(Ignored::Unspoken)?;
        match opening {
            Word::Fresh => Some(Opened::Fresh(named)),
            Word::Resume => Some(Opened::Resumed(named)),
            Word::Ingest
            | Word::Ledger
            | Word::Day
            | Word::Recall
            | Word::Check
            | Word::Measured
            | Word::Tree
            | Word::Memory
            | Word::Hook
            | Word::Findings
            | Word::Wait
            | Word::Session
            | Word::Brief
            | Word::Reconcile
            | Word::Version
            | Word::DryRun
            | Word::Install
            | Word::Until
            | Word::For
            | Word::Log => None,
        }
    }
}

impl Hooked {
    fn named(event: &Argument) -> Result<Hooked, Failure> {
        event.named().map(Hooked::On).ok_or(Failure::Usage)
    }
}
