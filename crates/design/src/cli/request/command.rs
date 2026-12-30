mod config;
mod emit;
mod finding;
mod harness;
mod hook;
mod ingest;
mod ledger;
mod memory;
mod planting;
mod recall;
mod session;
mod wait;

use console_ports::{Argument, Environment, Heard, Shown};
use logos::Logos;
use machine::{Answerer, Driven, Edge, Played, Tape};
use timer_ports::{Timeout, Wall};

use super::Ground;
use super::persistence::Persistence;
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
pub use config::Config;
use design_messages::Day;
pub use emit::Seizing;
use file_ports::Location;
use finding::Found;
pub use harness::{Harness, Outputs};
use hook::Hooked;
pub use hook::answers::Unread;
use ingest::{Ingest, Told};
use ledger::Spending;
pub use ledger::{Ledger, Spent};
use memory::Remember;
use planting::Rooting;
use recall::Recall;

use claude_ports::Opened;
use session::Spawning;
use transcript_ports::{Body, SessionId};
pub use wait::Watcher;
use wait::{Growing, Waiting};
use worktrees::Clearing;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Ingest(Persistence),
    Ledger(Option<Day>),
    Recall(Recall),
    Plant(Rooting),
    Remember,
    Hook(Hooked),
    Findings(Location),
    Wait(Waiting),
    Session(Spawning),
    Worktrees(Location),
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[token("ingest")]
    Ingest,
    #[token("ledger")]
    Ledger,
    #[token("--day")]
    Day,
    #[token("recall")]
    Recall,
    #[token("--check")]
    Check,
    #[token("--measured")]
    Measured,
    #[token("tree")]
    Tree,
    #[token("memory")]
    Memory,
    #[token("hook")]
    Hook,
    #[token("findings")]
    Findings,
    #[token("wait")]
    Wait,
    #[token("session")]
    Session,
    #[token("--brief")]
    Brief,
    #[token("--fresh")]
    Fresh,
    #[token("--resume")]
    Resume,
    #[token("worktrees")]
    Worktrees,
    #[token("--dry-run")]
    DryRun,
    #[token("--install")]
    Install,
    #[token("--until")]
    Until,
    #[token("--for")]
    For,
    #[token("--log")]
    Log,
}

impl Command {
    pub fn spoken(words: &[Argument]) -> Result<Command, Failure> {
        let heard: Vec<Option<Word>> = words.iter().map(Argument::word).collect();
        match (heard.as_slice(), words) {
            ([Some(Word::Ingest)], _) => Ok(Command::Ingest(Persistence::File)),
            ([Some(Word::Ingest), Some(Word::DryRun)], _) => Ok(Command::Ingest(Persistence::DryRun)),
            ([Some(Word::Ledger)], _) => Ok(Command::Ledger(None)),
            ([Some(Word::Ledger), Some(Word::Day), None], [_, _, day]) => {
                day.spelled::<Day>().map(|read| Command::Ledger(Some(read))).ok_or(Failure::Usage)
            }
            ([Some(Word::Recall)], _) => Ok(Command::Recall(Recall::Measured)),
            ([Some(Word::Recall), Some(Word::Check)], _) => Ok(Command::Recall(Recall::Checked)),
            ([Some(Word::Tree)], _) => Ok(Command::Plant(Rooting::Live)),
            ([Some(Word::Tree), Some(Word::Measured)], _) => Ok(Command::Plant(Rooting::Measured)),
            ([Some(Word::Memory)], _) => Ok(Command::Remember),
            ([Some(Word::Hook), Some(Word::Install)], _) => Ok(Command::Hook(Hooked::Install)),
            ([Some(Word::Worktrees), None], [_, checkout]) => Ok(Command::Worktrees(Location::from(checkout))),
            ([Some(Word::Wait), Some(Word::Until), _], [_, _, at]) => {
                at.spelled::<Wall>().map(Waiting::Until).map(Command::Wait).ok_or(Failure::Usage)
            }
            ([Some(Word::Wait), Some(Word::For), _], [_, _, span]) => {
                span.spelled::<Timeout>().map(Waiting::For).map(Command::Wait).ok_or(Failure::Usage)
            }
            ([Some(Word::Wait), Some(Word::For), _, Some(Word::Log), None], [_, _, span, _, log]) => {
                let watched = span.spelled::<Timeout>().map(|bound| Growing::new(bound, Location::from(log)));
                watched.map(Waiting::Growing).map(Command::Wait).ok_or(Failure::Usage)
            }
            (
                [Some(Word::Session), Some(Word::For), _, Some(Word::Brief), None, Some(opening), None, _],
                [_, _, span, _, brief, _, session, said],
            ) => {
                let appended = Location::from(brief);
                let opened = Word::opened(*opening, session);
                let spoken = span.spelled::<Timeout>().zip(opened).zip(said.spelled::<Body>());
                let spawning = spoken.map(|((cap, how), told)| Spawning::new(cap, appended, how, told));
                spawning.map(Command::Session).ok_or(Failure::Usage)
            }
            ([Some(Word::Hook), None], [_, event]) => Hooked::named(event).map(Command::Hook),
            ([Some(Word::Findings), None], [_, file]) => Ok(Command::Findings(Location::from(file))),
            _ => Err(Failure::Usage),
        }
    }

    pub fn heard(&self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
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
            | Command::Worktrees(_) => Ok(None),
        }
    }

    pub fn written<A: Answerer>(
        self,
        heard: Option<&Heard>,
        ground: &Ground,
        tape: Tape<'_, A>,
    ) -> Result<Uttered, Failure> {
        let played = match self {
            Command::Ingest(persistence) => {
                Ingest::new(persistence, Told::new(Outcome::Ingested)).take(ground).driven(tape)
            }
            Command::Ledger(day) => Spending::new(day).take(ground).driven(tape),
            Command::Recall(recall) => recall.take(ground).driven(tape),
            Command::Plant(rooting) => rooting.take(ground).driven(tape),
            Command::Remember => Remember.take(ground).driven(tape),
            Command::Hook(hook) => Played::Out(hook.answered(heard, ground, tape)),
            Command::Findings(given) => Found::new(given).take(ground).driven(tape),
            Command::Wait(waiting) => waiting.take(ground).driven(tape),
            Command::Session(spawning) => spawning.take(ground).driven(tape),
            Command::Worktrees(checkout) => match Clearing::new(ground.resolved(&checkout)).driven(tape) {
                Played::Out(cleared) => Played::Out(Ok(Uttered::new(Shown::said(cleared), Ok(Outcome::Cleared)))),
                Played::Short(exhausted) => Played::Short(exhausted),
            },
        };
        Command::ended(played)
    }

    fn ended<Out>(played: Played<Result<Out, Failure>>) -> Result<Out, Failure> {
        match played {
            Played::Out(ended) => ended,
            Played::Short(exhausted) => Err(Failure::Unanswered(exhausted)),
        }
    }
}

impl Word {
    fn opened(opening: Word, session: &Argument) -> Option<Opened> {
        let named = session.spelled::<SessionId>()?;
        match opening {
            Word::Fresh => Some(Opened::fresh(named)),
            Word::Resume => Some(Opened::resumed(named)),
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
            | Word::Worktrees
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
        event.word().map(Hooked::On).ok_or(Failure::Usage)
    }
}
