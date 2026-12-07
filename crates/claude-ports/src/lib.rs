#![deny(clippy::wildcard_enum_match_arm)]

pub mod running;

use std::fmt;
use std::time::Duration;

use dispatch_ports::{Heard, Printed, Started};
use file_ports::Location;
use json_ports::{Json, JsonFailure};
use machine::Request;
use timer_ports::Elapsed;
use transcript_ports::SessionId;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", "--output-format", "json", "--setting-sources", "user", "--strict-mcp-config",
        "--tools", "", "--model", model,
    ),
    fed = said,
    timeout = 300,
    answer = heard(Reply),
    failed,
)]
pub struct Prompt {
    said: String,
    model: Model,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", "--output-format", "json", "--setting-sources", "user", "--strict-mcp-config",
        "--tools", "", "--model", model,
    ),
    fed = said,
    timeout = 900,
    answer = heard(Reply),
    failed,
)]
pub struct Long {
    said: String,
    model: Model,
    directory: Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::Display)]
#[strum(serialize_all = "lowercase")]
pub enum Model {
    Haiku,
    Sonnet,
    Opus,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", said, "--resume", session, "--model", "opus", "--permission-mode", "bypassPermissions",
        "--disallowed-tools", "SendMessage", "Agent", "Workflow", "--append-system-prompt-file", brief.display(),
        "--output-format", "stream-json", "--verbose",
    ),
    detached,
    answer = heard(Started),
)]
pub struct Resume {
    pub said: String,
    pub session: SessionId,
    pub brief: Location,
    pub directory: Location,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    result: String,
    took: Elapsed,
}

#[derive(Debug, thiserror::Error)]
pub enum Unreplied {
    #[error("claude's output is not its JSON result")]
    Malformed(#[from] JsonFailure),
    #[error("claude's result is not a success")]
    Unsucceeded,
    #[error("claude's result is an error")]
    Errored,
}

#[derive(Debug, serde::Deserialize)]
struct Envelope {
    subtype: Subtype,
    #[serde(default)]
    is_error: Flagged,
    result: Option<String>,
    #[serde(default)]
    duration_ms: Option<u64>,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool")]
enum Flagged {
    Error,
    #[default]
    Result,
}

impl From<bool> for Flagged {
    fn from(is_error: bool) -> Flagged {
        if is_error { Flagged::Error } else { Flagged::Result }
    }
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Subtype {
    #[serde(rename = "success")]
    Success,
    #[serde(other)]
    Other,
}

impl Prompt {
    pub fn new(shown: &impl fmt::Display, model: Model, directory: &Location) -> Prompt {
        Prompt { said: shown.to_string(), model, directory: directory.clone() }
    }
}

impl Long {
    pub fn new(shown: &impl fmt::Display, model: Model, directory: &Location) -> Long {
        Long { said: shown.to_string(), model, directory: directory.clone() }
    }
}

impl Heard for Reply {
    type Unheard = Unreplied;

    fn heard(printed: &Printed) -> Result<Reply, Unreplied> {
        let envelope: Envelope = Json::read(printed.read())?;
        match (envelope.is_error, envelope.subtype, envelope.result) {
            (Flagged::Error, _subtype, _result) => Err(Unreplied::Errored),
            (Flagged::Result, Subtype::Success, Some(result)) => {
                let took = Elapsed::from(Duration::from_millis(envelope.duration_ms.unwrap_or_default()));
                Ok(Reply { result, took })
            }
            (Flagged::Result, Subtype::Success, None) | (Flagged::Result, Subtype::Other, _) => {
                Err(Unreplied::Unsucceeded)
            }
        }
    }
}

impl AsRef<str> for Reply {
    fn as_ref(&self) -> &str {
        &self.result
    }
}

impl Reply {
    #[must_use]
    pub fn took(&self) -> Elapsed {
        self.took
    }
}
