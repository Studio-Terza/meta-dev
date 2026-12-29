use console_ports::Shown;
use json_derive::Ours;
use json_ports::Json;
use machine::{Edge, Ended, Written};
use newtype_derive::{Newtype, Serialize};

use crate::cli::failure::Failure;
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

impl Edge<Result<Written, Failure>> for Concluding {
    type Next = Ended<Result<Reply, Failure>>;

    fn take(self, queued: Result<Written, Failure>) -> Ended<Result<Reply, Failure>> {
        Ended::new(queued.and(self.reply))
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
    pub fn uttered(self) -> Result<Uttered, Failure> {
        match self {
            Reply::Pass(outcome) => Ok(Uttered::silent(Ok(outcome))),
            Reply::Block { reason } => {
                Envelope::Decided { decision: Decision::Block, reason: Reason(reason.read()) }.uttered(Outcome::Blocked)
            }
            Reply::Deny { reason } => Envelope::Specific {
                output: Specific::Denied {
                    event: HookEvent::PreToolUse,
                    decision: Permission::Deny,
                    reason: Reason(reason.read()),
                },
            }
            .uttered(Outcome::Blocked),
            Reply::Context { told, outcome } => Envelope::Specific {
                output: Specific::Contextual { event: HookEvent::PostToolUse, context: Reason(told.read()) },
            }
            .uttered(outcome),
        }
    }
}

impl Envelope<'_> {
    fn uttered(&self, outcome: Outcome) -> Result<Uttered, Failure> {
        let json = Json::Compact.written(self).map_err(Failure::Render)?;
        Ok(Uttered::new(Shown::said(format_args!("{json}\n")), Ok(outcome)))
    }
}
