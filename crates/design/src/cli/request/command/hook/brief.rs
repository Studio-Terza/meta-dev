use design_messages::OwnerHistory;
use file_ports::Files;
use invariants::Ignoring;
use json_ports::{Fields, Lenient};
use machine::{Driven, Edge, Ended, Played, Tape};
use store_ports::Store;
use transcript_ports::Body;

use super::super::Ground;
use super::super::ingest::Ingest;
use super::answers::{Answers, Moment};
use super::bounds::Briefed;
use super::reply::{Briefing, Reply, Telling, Told};
use crate::cli::failure::Failure;
use crate::cli::request::Kept;
use crate::cli::request::ignored::Ignored;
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
#[edge(on = Option<Answers>, to = Ended<Result<Reply<'brief>, Failure>>, by = Rewriting::rewritten)]
struct Rewriting<'brief> {
    brief: &'brief Brief,
    body: &'brief Body,
}

impl Brief {
    pub fn told<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'_>, Failure>> {
        let passed = || Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))));
        let Some(body) = self.said.body() else { return passed().driven(tape) };
        let scratch = ground.kept(Kept::Agents);
        let store = ground.store();
        let prepared = ground.prepared(&scratch).and_then(|_made| Ingest::read(store, &ground.transcripts()));
        match prepared.map(|_tally| store.read(OwnerHistory).ignoring(Ignored::Unanswered)) {
            Ok(Some(history)) => {
                let rewriting = Rewriting { brief: self, body };
                Answers::searched(&scratch, body, Moment::Briefing, &history, rewriting).driven(tape)
            }
            Ok(None) => passed().driven(tape),
            Err(failure) => Ended(Err(failure)).driven(tape),
        }
    }

    pub fn bounded(&self) -> Option<Briefed> {
        Briefed::told(self.said.body()?.as_ref())
    }
}

impl<'brief> Rewriting<'brief> {
    fn rewritten(self, answers: Option<Answers>) -> Ended<Result<Reply<'brief>, Failure>> {
        Ended(Ok(answers.map_or(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)), |found| {
            let said = self.brief.said.telling(format!("{}\n\n{found}", self.body));
            Reply::Rewrite { input: Told::new(said, &self.brief.rest) }
        })))
    }
}

impl Said {
    fn body(&self) -> Option<&Body> {
        match self {
            Said::Prompt(body) => Some(body),
            Said::Message(body) => body.read(),
        }
    }

    fn telling(&self, text: String) -> Telling {
        match self {
            Said::Prompt(_) => Telling::Prompt(Briefing::new(text)),
            Said::Message(_) => Telling::Message(Briefing::new(text)),
        }
    }
}
