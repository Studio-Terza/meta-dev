use design_messages::{OwnerHistory, Said as History};
use file_ports::Text;
use invariants::Ignoring;
use json_ports::{Fields, JsonFailure, Lenient, Raw};
use machine::{Answerer, Driven, Ended, Fetch, Make, Played, Read, Refusal, Tape, Written};
use machine_derive::{Edge, Next, State};
use transcript_ports::Body;

use super::super::Ground;
use super::super::ingest::{Ingest, Tally};
use super::answers::{Answers, Moment};
use super::bounds::Briefed;
use super::reply::{Briefing, Reply, Telling, Told};
use super::tree::{Grove, Looked, Looking, Tree};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Kept, Place};
use crate::{HookEvent, Outcome};

#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Raw")]
pub struct Brief {
    said: Said,
    rest: Fields,
}

#[derive(Debug, serde::Deserialize)]
struct Saying {
    prompt: Option<Body>,
    message: Option<Lenient<Body>>,
}

#[derive(Debug, serde::Deserialize, strum::IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
enum Said {
    Prompt(Body),
    Message(Lenient<Body>),
}

#[derive(Edge, Debug)]
#[edge(on = Result<Tally, Failure>, to = Ingested<'brief>, by = Rewriting::ingested)]
#[edge(on = Answers, to = Ended<Result<Reply<'brief>, Failure>>, by = Rewriting::rewritten)]
struct Rewriting<'brief> {
    brief: &'brief Brief,
    body: &'brief Body,
    scratch: Place,
    file: Place,
}

#[derive(Next, Debug)]
enum Ingested<'brief> {
    Gathering(Gathering<'brief>),
    Ended(Ended<Result<Reply<'brief>, Failure>>),
}

impl TryFrom<Raw> for Brief {
    type Error = JsonFailure;

    fn try_from(raw: Raw) -> Result<Brief, JsonFailure> {
        let saying: Saying = raw.decoded()?;
        let said = saying.said().ok_or_else(|| JsonFailure::unread(Brief::UNSAID))?;
        let rest = raw.decoded::<Fields>()?.without((&said).into());
        Ok(Brief { said, rest })
    }
}

impl Saying {
    fn said(self) -> Option<Said> {
        let prompt = self.prompt.map(Said::Prompt);
        prompt.or_else(|| self.message.map(Said::Message))
    }
}

impl Brief {
    const UNSAID: &'static str = "a brief says a prompt or a message";

    pub fn told<'brief, A: Answerer>(
        &'brief self,
        ground: &Ground,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'brief>, Failure>> {
        match self.said.body() {
            Some(body) => {
                let rewriting =
                    Rewriting { brief: self, body, scratch: ground.kept(Kept::Agents), file: ground.kept(Kept::Tree) };
                Ingest::begun(ground, Persistence::File, rewriting).driven(tape)
            }
            None => Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)))).driven(tape),
        }
    }

    pub fn bounded(&self) -> Option<Briefed> {
        Briefed::told(self.said.body()?)
    }
}

#[derive(State, Debug)]
#[state(Next = Looked<Rewriting<'brief>>, by = Rewriting::gathering)]
struct Gathering<'brief> {
    #[asks]
    scratch: Make,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    tree: Read,
    rewriting: Rewriting<'brief>,
}

impl<'brief> Rewriting<'brief> {
    fn ingested(self, ingested: Result<Tally, Failure>) -> Ingested<'brief> {
        match ingested {
            Ok(_tally) => Ingested::Gathering(Gathering {
                scratch: Make(self.scratch.file()),
                owners: Fetch(OwnerHistory),
                tree: Read(self.file.file()),
                rewriting: self,
            }),
            Err(failure) => Ingested::Ended(Ended(Err(failure))),
        }
    }

    fn rewritten(self, answers: Answers) -> Ended<Result<Reply<'brief>, Failure>> {
        Ended(Ok(answers.shown().map_or(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)), |found| {
            let said = self.brief.said.telling(Briefing::new(format!("{}\n\n{}", self.body, found.read())));
            Reply::Rewrite { input: Told::new(said, &self.brief.rest) }
        })))
    }

    fn gathering(
        state: Gathering<'brief>,
        made: Result<Written, Refusal>,
        owners: Result<Vec<History>, Refusal>,
        planted: Result<Text, Refusal>,
    ) -> Looked<Rewriting<'brief>> {
        let rewriting = state.rewriting;
        match (made, owners.ignoring(Ignored::Unanswered)) {
            (Err(refused), _history) => Looked::Found(Ended(Err(Failure::Refused(refused)))),
            (Ok(_made), Some(history)) => {
                let (scratch, file) = (rewriting.scratch.clone(), rewriting.file.clone());
                let looking = Looking {
                    scratch: &scratch,
                    said: rewriting.body,
                    moment: Moment::Briefing,
                    history: &history,
                    file: &file,
                };
                Grove::looked(looking, Tree::read(planted), rewriting)
            }
            (Ok(_made), None) => Looked::Found(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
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
