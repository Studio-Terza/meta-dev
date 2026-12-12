use console_ports::{Heard, Shown};
use invariants::Ignoring;
use json_derive::Ours;
use json_ports::{Decode, Fields, Json};
use machine::{Answerer, Ended, Played, Tape};
use machine_derive::Edge;
use newtype::Wrapping;
use newtype_derive::{Newtype, Serialize};

use super::super::Ground;
use super::super::emit::Applied;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};

pub trait Hook: Decode {
    fn heard(heard: Heard) -> Result<Self, Failure> {
        Json::read(heard.inner()).map_err(Failure::Unheard)
    }

    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>>;
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Ended<Result<Reply<'static>, Failure>>, by = Concluding::concluded)]
pub struct Concluding {
    reply: Result<Reply<'static>, Failure>,
}

impl Concluding {
    pub fn new(reply: Result<Reply<'static>, Failure>) -> Concluding {
        Concluding { reply }
    }

    fn concluded(self, applied: Applied) -> Ended<Result<Reply<'static>, Failure>> {
        let Applied { queued, stored } = applied;
        let _stored = stored.ignoring(Ignored::Unremembered);
        Ended(queued.and(self.reply))
    }
}

#[derive(Debug, serde::Serialize, Ours)]
pub struct Told<'hook> {
    #[serde(flatten)]
    said: Telling,
    #[serde(flatten)]
    rest: &'hook Fields,
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(rename_all = "lowercase")]
pub enum Telling {
    Prompt(Briefing),
    Message(Briefing),
}

#[derive(Newtype, Serialize, Debug)]
pub struct Briefing(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Reason<'reply>(&'reply str);

#[derive(Debug)]
pub enum Reply<'hook> {
    Pass(Outcome),
    Block { reason: Shown },
    Deny { reason: Shown },
    Rewrite { input: Told<'hook> },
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
    Rewritten {
        #[serde(rename = "hookEventName")]
        event: HookEvent,
        #[serde(rename = "updatedInput")]
        input: &'reply Told<'reply>,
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

impl<'hook> Told<'hook> {
    pub fn new(said: Telling, rest: &'hook Fields) -> Told<'hook> {
        Told { said, rest }
    }
}

impl Reply<'_> {
    pub fn uttered(&self) -> Result<Uttered, Failure> {
        self.envelope().map_or_else(
            || Ok(Uttered::silent(Ok(self.outcome()))),
            |envelope| {
                let json = Json::Compact.written(&envelope).map_err(Failure::Render)?;
                Ok(Uttered::new(Shown::said(format_args!("{json}\n")), Ok(self.outcome())))
            },
        )
    }

    fn outcome(&self) -> Outcome {
        match self {
            Reply::Pass(outcome) | Reply::Context { outcome, .. } => outcome.clone(),
            Reply::Block { .. } | Reply::Deny { .. } => Outcome::Blocked,
            Reply::Rewrite { .. } => Outcome::Briefed,
        }
    }

    fn envelope(&self) -> Option<Envelope<'_>> {
        match self {
            Reply::Pass(_) => None,
            Reply::Block { reason } => {
                Some(Envelope::Decided { decision: Decision::Block, reason: Reason(reason.read()) })
            }
            Reply::Deny { reason } => Some(Envelope::Specific {
                output: Specific::Denied {
                    event: HookEvent::PreToolUse,
                    decision: Permission::Deny,
                    reason: Reason(reason.read()),
                },
            }),
            Reply::Rewrite { input } => {
                Some(Envelope::Specific { output: Specific::Rewritten { event: HookEvent::PreToolUse, input } })
            }
            Reply::Context { told, .. } => Some(Envelope::Specific {
                output: Specific::Contextual { event: HookEvent::PostToolUse, context: Reason(told.read()) },
            }),
        }
    }
}
