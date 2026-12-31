mod hook;
mod session;

use console_ports::{Argument, Environment, Heard, Shown};
use logos::Logos;
use machine::{Answerer, Driven, Edge};
use timer_ports::Timeout;

use super::{Ground, Kept};
use crate::cli::failure::Failure;
use file_ports::Location;
use hook::Hooked;
use remember::Recall;

use claude_ports::Opened;
use session::Spawning;
use transcript_ports::{Body, SessionId};
use worktrees::Clearing;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Recall(Recall),
    Hook(Hooked),
    Session(Spawning),
    Worktrees(Location),
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[token("recall")]
    Recall,
    #[token("--check")]
    Check,
    #[token("hook")]
    Hook,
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
    #[token("--for")]
    For,
}

impl Command {
    pub fn spoken(words: &[Argument]) -> Result<Command, Failure> {
        let heard: Vec<Option<Word>> = words.iter().map(Argument::word).collect();
        match (heard.as_slice(), words) {
            ([Some(Word::Recall)], _) => Ok(Command::Recall(Recall::Measured)),
            ([Some(Word::Recall), Some(Word::Check)], _) => Ok(Command::Recall(Recall::Checked)),
            ([Some(Word::Hook), Some(Word::Install)], _) => Ok(Command::Hook(Hooked::Install)),
            ([Some(Word::Worktrees), None], [_, checkout]) => Ok(Command::Worktrees(Location::from(checkout))),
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
            _ => Err(Failure::Usage),
        }
    }

    pub fn heard(&self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
        match self {
            Command::Hook(Hooked::On(_)) => environment.input().map(Some).map_err(Failure::Deaf),
            Command::Recall(_) | Command::Hook(Hooked::Install) | Command::Session(_) | Command::Worktrees(_) => {
                Ok(None)
            }
        }
    }

    pub fn told(self, heard: Option<&Heard>, ground: &Ground, answers: &impl Answerer) -> Result<Shown, Failure> {
        match self {
            Command::Recall(recall) => Ok(recall.answered(&ground.places(), ground.kept(Kept::Record), answers)?),
            Command::Hook(hook) => hook.answered(heard, ground, answers),
            Command::Session(spawning) => spawning.take(ground).driven(answers),
            Command::Worktrees(checkout) => Ok(Shown::said(Clearing::new(ground.resolved(&checkout)).driven(answers))),
        }
    }
}

impl Word {
    fn opened(opening: Word, session: &Argument) -> Option<Opened> {
        let named = session.spelled::<SessionId>()?;
        match opening {
            Word::Fresh => Some(Opened::fresh(named)),
            Word::Resume => Some(Opened::resumed(named)),
            Word::Recall
            | Word::Check
            | Word::Hook
            | Word::Session
            | Word::Brief
            | Word::Worktrees
            | Word::Install
            | Word::For => None,
        }
    }
}

impl Hooked {
    fn named(event: &Argument) -> Result<Hooked, Failure> {
        event.word().map(Hooked::On).ok_or(Failure::Usage)
    }
}
