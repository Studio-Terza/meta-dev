mod hook;
mod session;

use console_ports::{Argument, Environment, Heard, Shown};
use logos::Logos;
use machine::{Answerer, Driven, Edge, Played, Tape};
use timer_ports::Timeout;

use super::{Ground, Kept};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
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

    pub fn written<A: Answerer>(
        self,
        heard: Option<&Heard>,
        ground: &Ground,
        tape: Tape<'_, A>,
    ) -> Result<Uttered, Failure> {
        let played = match self {
            Command::Recall(recall) => {
                let scored = Command::ended(recall.answered(&ground.places(), ground.kept(Kept::Record), tape));
                Played::Out(scored.map(|shown| Uttered::new(shown, Ok(Outcome::Recalled))))
            }
            Command::Hook(hook) => Played::Out(hook.answered(heard, ground, tape)),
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
