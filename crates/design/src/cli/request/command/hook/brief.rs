use design_messages::{OwnerHistory, Said as History};
use invariants::Ignoring;
use json_ports::{Fields, Lenient};
use machine::{Driven, Edge, Ended, Fetch, Make, Next, Played, Refusal, State, Tape, Written};
use transcript_ports::Body;

use super::super::Ground;
use super::super::ingest::{Ingest, Tally};
use super::answers::{Answers, Moment, Search};
use super::bounds::Briefed;
use super::reply::{Briefing, Reply, Telling, Told};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Kept, Place};
use crate::{HookEvent, Outcome};

#[derive(Debug, serde::Deserialize)]
pub struct Brief {
    #[serde(flatten)]
    said: Said,
    #[serde(flatten)]
    rest: Fields,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Said {
    Prompt(Body),
    Message(Lenient<Body>),
}

#[derive(Edge, Debug)]
#[edge(on = Result<Tally, Failure>, to = Ingested<'brief>, by = Rewriting::ingested)]
#[edge(on = Option<Answers>, to = Ended<Result<Reply<'brief>, Failure>>, by = Rewriting::rewritten)]
struct Rewriting<'brief> {
    brief: &'brief Brief,
    body: &'brief Body,
    scratch: Place,
}

#[derive(Next, Debug)]
enum Ingested<'brief> {
    Gathering(Gathering<'brief>),
    Ended(Ended<Result<Reply<'brief>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Search<Rewriting<'brief>>, by = Gathering::gathered)]
struct Gathering<'brief> {
    #[asks]
    asks: (Make, Fetch<OwnerHistory>),
    rewriting: Rewriting<'brief>,
}

impl Brief {
    pub fn told<'brief>(&'brief self, ground: &Ground<'_>, tape: Tape<'_>) -> Played<Result<Reply<'brief>, Failure>> {
        match self.said.body() {
            Some(body) => {
                let rewriting = Rewriting { brief: self, body, scratch: ground.kept(Kept::Agents) };
                Ingest::begun(ground, Persistence::File, rewriting).driven(tape)
            }
            None => Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)))).driven(tape),
        }
    }

    pub fn bounded(&self) -> Option<Briefed> {
        Briefed::told(self.said.body()?)
    }
}

impl<'brief> Rewriting<'brief> {
    fn ingested(self, ingested: Result<Tally, Failure>) -> Ingested<'brief> {
        match ingested {
            Ok(_tally) => Ingested::Gathering(Gathering {
                asks: (Make(self.scratch.file()), Fetch(OwnerHistory)),
                rewriting: self,
            }),
            Err(failure) => Ingested::Ended(Ended(Err(failure))),
        }
    }

    fn rewritten(self, answers: Option<Answers>) -> Ended<Result<Reply<'brief>, Failure>> {
        Ended(Ok(answers.map_or(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)), |found| {
            let said = self.brief.said.telling(Briefing::new(format!("{}\n\n{found}", self.body)));
            Reply::Rewrite { input: Told::new(said, &self.brief.rest) }
        })))
    }
}

impl<'brief> Gathering<'brief> {
    fn gathered(
        self,
        (made, history): (Result<Written, Refusal>, Result<Vec<History>, Refusal>),
    ) -> Search<Rewriting<'brief>> {
        let rewriting = self.rewriting;
        match (made, history.ignoring(Ignored::Unanswered)) {
            (Err(refused), _history) => Search::Found(Ended(Err(Failure::Refused(refused)))),
            (Ok(_made), Some(history)) => {
                let scratch = rewriting.scratch.clone();
                Answers::searched(&scratch, rewriting.body, Moment::Briefing, history, rewriting)
            }
            (Ok(_made), None) => Search::Found(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
        }
    }
}

impl Said {
    fn body(&self) -> Option<&Body> {
        match self {
            Said::Prompt(body) => Some(body),
            Said::Message(body) => body.read(),
        }
    }

    fn telling(&self, briefing: Briefing) -> Telling {
        match self {
            Said::Prompt(_) => Telling::Prompt(briefing),
            Said::Message(_) => Telling::Message(briefing),
        }
    }
}
