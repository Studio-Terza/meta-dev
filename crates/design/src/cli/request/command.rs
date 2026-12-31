mod config;
mod finding;
mod hook;
mod ledger;
mod session;
mod wait;

use console_ports::{Argument, Environment, Heard, Shown};
use logos::Logos;
use machine::{Answerer, Driven, Edge, Played, Tape};
use timer_ports::{Timeout, Wall};

use super::{Ground, Kept};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
pub use config::Config;
use design_messages::Day;
use file_ports::Location;
use finding::Found;
use hook::Hooked;
use ledger::Spending;
pub use ledger::{Ledger, Spent};
use remember::Recall;

use claude_ports::Opened;
use session::Spawning;
use transcript_ports::{Body, SessionId};
pub use wait::Watcher;
use wait::{Growing, Waiting};
use worktrees::Clearing;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Ledger(Option<Day>),
    Recall(Recall),
    Hook(Hooked),
    Findings(Location),
    Wait(Waiting),
    Session(Spawning),
    Worktrees(Location),
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[token("ledger")]
    Ledger,
    #[token("--day")]
    Day,
    #[token("recall")]
    Recall,
    #[token("--check")]
    Check,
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
            ([Some(Word::Ledger)], _) => Ok(Command::Ledger(None)),
            ([Some(Word::Ledger), Some(Word::Day), None], [_, _, day]) => {
                day.spelled::<Day>().map(|read| Command::Ledger(Some(read))).ok_or(Failure::Usage)
            }
            ([Some(Word::Recall)], _) => Ok(Command::Recall(Recall::Measured)),
            ([Some(Word::Recall), Some(Word::Check)], _) => Ok(Command::Recall(Recall::Checked)),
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
            Command::Ledger(_)
            | Command::Recall(_)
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
            Command::Ledger(day) => Spending::new(day).take(ground).driven(tape),
            Command::Recall(recall) => {
                let scored = Command::ended(recall.answered(&ground.places(), ground.kept(Kept::Record), tape));
                Played::Out(scored.map(|shown| Uttered::new(shown, Ok(Outcome::Recalled))))
            }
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

    fn ended<Out, Failed>(played: Played<Result<Out, Failed>>) -> Result<Out, Failure>
    where
        Failure: From<Failed>,
    {
        match played {
            Played::Out(ended) => ended.map_err(Failure::from),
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
            Word::Ledger
            | Word::Day
            | Word::Recall
            | Word::Check
            | Word::Hook
            | Word::Findings
            | Word::Wait
            | Word::Session
            | Word::Brief
            | Word::Worktrees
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
