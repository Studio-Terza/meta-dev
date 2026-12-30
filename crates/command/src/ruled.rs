use console_ports::Shown;
use json_ports::{Json, JsonFailure};

use crate::refusal::Refusal;

#[derive(Debug)]
pub enum Ruled {
    Allowed,
    Refused(Refusal),
}

#[derive(json_derive::Ours, serde::Serialize, Debug)]
struct Reply {
    #[serde(rename = "hookSpecificOutput")]
    output: Denied,
}

#[derive(json_derive::Ours, serde::Serialize, Debug)]
#[serde(tag = "hookEventName", rename = "PreToolUse")]
struct Denied {
    #[serde(rename = "permissionDecision")]
    decision: Decision,
    #[serde(rename = "permissionDecisionReason")]
    reason: Shown,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Deny,
}

impl Ruled {
    pub fn shown(&self) -> Result<Shown, JsonFailure> {
        match self {
            Ruled::Allowed => Ok(Shown::default()),
            Ruled::Refused(refusal) => {
                let reason = Shown::said(format_args!("{refusal}\n{}", Json::Compact.written(refusal)?));
                let output = Denied { decision: Decision::Deny, reason };
                Json::Compact.written(&Reply { output }).map(|json| Shown::said(format_args!("{json}\n")))
            }
        }
    }
}
