use console_ports::{Heard, Shown};
use invariants::Ignoring;
use json_derive::Ours;
use json_ports::{Decode, Json};
use machine::{Answerer, Ended, Played, Tape};
use machine_derive::Edge;
use newtype_derive::{Newtype, Serialize};

use super::super::Ground;
use super::super::emit::Applied;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};

pub trait Hook: Decode {
    fn heard(heard: Heard) -> Result<Self, Failure> {
        heard.read().map_err(Failure::Unheard)
    }

    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground,
        tape: Tape<A>,
    ) -> Played<Result<Reply, Failure>>;
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Ended<Result<Reply, Failure>>, by = Concluding::concluded)]
pub struct Concluding {
    reply: Result<Reply, Failure>,
}

impl Concluding {
    pub fn new(reply: Result<Reply, Failure>) -> Concluding {
        Concluding { reply }
    }

    fn concluded(self, applied: Applied) -> Ended<Result<Reply, Failure>> {
        let Applied { queued, stored } = applied;
        let _stored = stored.ignoring(Ignored::Unremembered);
        Ended(queued.and(self.reply))
    }
}

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Reason<'reply>(&'reply str);

#[derive(Debug)]
pub enum Reply {
    Pass(Outcome),
    Block { reason: Shown },
    Deny { reason: Shown },
    Context { told: Shown, outcome: Outcome },
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(untagged)]
enum Envelope<'reply> {
    Decided {
        decision: Decision,
        reason: Reason<'reply>,
    },
    Specific {
        #[serde(rename = "hookSpecificOutput")]
        output: Specific<'reply>,
    },
}

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
enum Decision {
    #[serde(rename = "block")]
    Block,
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(untagged)]
enum Specific<'reply> {
    Denied {
        #[serde(rename = "hookEventName")]
        event: HookEvent,
        #[serde(rename = "permissionDecision")]
        decision: Permission,
        #[serde(rename = "permissionDecisionReason")]
        reason: Reason<'reply>,
    },
    Contextual {
        #[serde(rename = "hookEventName")]
        event: HookEvent,
        #[serde(rename = "additionalContext")]
        context: Reason<'reply>,
    },
}

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
enum Permission {
    #[serde(rename = "deny")]
    Deny,
}

impl Reply {
    pub fn uttered(&self) -> Result<Uttered, Failure> {
        match self {
            Reply::Pass(outcome) => Ok(Uttered::silent(Ok(outcome.clone()))),
            Reply::Block { reason } => {
                let decided = Envelope::Decided { decision: Decision::Block, reason: Reason(reason.read()) };
                decided.uttered(Outcome::Blocked)
            }
            Reply::Deny { reason } => {
                let denied = Specific::Denied {
                    event: HookEvent::PreToolUse,
                    decision: Permission::Deny,
                    reason: Reason(reason.read()),
                };
                Envelope::Specific { output: denied }.uttered(Outcome::Blocked)
            }
            Reply::Context { told, outcome } => {
                let contextual = Specific::Contextual { event: HookEvent::PostToolUse, context: Reason(told.read()) };
                Envelope::Specific { output: contextual }.uttered(outcome.clone())
            }
        }
    }
}

impl Envelope<'_> {
    fn uttered(&self, outcome: Outcome) -> Result<Uttered, Failure> {
        let json = Json::Compact.written(self).map_err(Failure::Render)?;
        Ok(Uttered::new(Shown::said(format_args!("{json}\n")), Ok(outcome)))
    }
}
