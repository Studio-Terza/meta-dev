#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use file_ports::Location;
use json_derive::Foreign;
use json_ports::{Grammar, Json, JsonFailure};
use machine_derive::Request;
use newtype::Wrapping;
use timer_ports::Timeout;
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

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", opened.flag(), opened.session(), "--model", model,
        "--permission-mode", "bypassPermissions",
        "--disallowed-tools", "SendMessage", "Agent", "Workflow",
        "--append-system-prompt-file", brief.display(),
        "--output-format", "stream-json", "--verbose",
    ),
    fed = said,
    timeout = *cap.inner(),
    inherited,
    answer = ran,
)]
pub struct Session {
    said: String,
    opened: Opened,
    model: Model,
    brief: Location,
    cap: Timeout,
    directory: Location,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Fresh(SessionId),
    Resumed(SessionId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::Display)]
#[strum(serialize_all = "lowercase")]
pub enum Model {
    Haiku,
    Sonnet,
    Opus,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Reply(String);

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

impl Session {
    #[must_use]
    pub fn new(
        said: &impl fmt::Display,
        opened: Opened,
        brief: &Location,
        cap: Timeout,
        directory: &Location,
    ) -> Session {
        Session {
            said: said.to_string(),
            opened,
            model: Model::Opus,
            brief: brief.clone(),
            cap,
            directory: directory.clone(),
        }
    }
}

impl Opened {
    const FRESH: &'static str = "--session-id";
    const RESUMED: &'static str = "--resume";

    fn flag(&self) -> &'static str {
        match self {
            Opened::Fresh(_session) => Opened::FRESH,
            Opened::Resumed(_session) => Opened::RESUMED,
        }
    }

    fn session(&self) -> &SessionId {
        match self {
            Opened::Fresh(session) | Opened::Resumed(session) => session,
        }
    }
}

impl Grammar<'_> for Reply {
    type Unread = Unreplied;

    fn parsed(printed: &str) -> Result<Reply, Unreplied> {
        let envelope: Envelope = Json::read(printed)?;
        match (envelope.is_error, envelope.subtype, envelope.result) {
            (Flagged::Error, _subtype, _result) => Err(Unreplied::Errored),
            (Flagged::Result, Subtype::Success, Some(result)) => Ok(Reply(result)),
            (Flagged::Result, Subtype::Success, None) | (Flagged::Result, Subtype::Other, _) => {
                Err(Unreplied::Unsucceeded)
            }
        }
    }
}

impl AsRef<str> for Reply {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
