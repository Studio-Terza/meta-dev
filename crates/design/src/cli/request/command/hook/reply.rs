use console_ports::Shown;
use invariants::Ignoring;
use json_derive::Ours;
use json_ports::Json;
use machine::{Edge, Ended};
use newtype_derive::{Newtype, Serialize};

use super::super::emit::Applied;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};

#[derive(Debug)]
pub struct Concluding {
    reply: Result<Reply, Failure>,
}

impl Concluding {
    pub fn new(reply: Result<Reply, Failure>) -> Concluding {
        Concluding { reply }
    }
}

impl Edge<Applied> for Concluding {
    type Next = Ended<Result<Reply, Failure>>;

    fn take(self, applied: Applied) -> Ended<Result<Reply, Failure>> {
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
            Reply::Context { told, .. } => Some(Envelope::Specific {
                output: Specific::Contextual { event: HookEvent::PostToolUse, context: Reason(told.read()) },
            }),
        }
    }
}
