#![deny(clippy::wildcard_enum_match_arm)]

use file_ports::{Location, Text};
use json_derive::Foreign;
use json_ports::{Decode, Grammar, Json, JsonFailure, Switch};
use machine_derive::Request;
use number_ports::Count;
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
    pub said: Text,
    pub model: Model,
    pub directory: Location,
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
    pub said: Text,
    pub model: Model,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", <&str>::from(opened), opened, "--model", "opus",
        "--permission-mode", "bypassPermissions",
        "--disallowed-tools", "SendMessage", "Agent", "Workflow",
        "--append-system-prompt-file", brief,
        "--output-format", "stream-json", "--verbose",
    ),
    fed = said,
    timeout = cap,
    inherited,
    answer = ran,
)]
pub struct Session {
    pub said: Text,
    pub opened: Opened,
    pub brief: Location,
    pub cap: Timeout,
    pub directory: Location,
}

#[derive(strum::IntoStaticStr, derive_more::Display, Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    #[strum(serialize = "--session-id")]
    Fresh(SessionId),
    #[strum(serialize = "--resume")]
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
pub struct Reply(Text);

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
    is_error: Switch,
    result: Option<Text>,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Subtype {
    #[serde(rename = "success")]
    Success,
    #[serde(other)]
    Other,
}

impl Grammar for Reply {
    type Unread = Unreplied;

    fn parsed(printed: &Text) -> Result<Reply, Unreplied> {
        let envelope: Envelope = Json::read(printed)?;
        match (envelope.is_error, envelope.subtype, envelope.result) {
            (Switch::On, _subtype, _result) => Err(Unreplied::Errored),
            (Switch::Off, Subtype::Success, Some(result)) => Ok(Reply(result)),
            (Switch::Off, Subtype::Success, None) | (Switch::Off, Subtype::Other, _) => Err(Unreplied::Unsucceeded),
        }
    }
}

impl Reply {
    pub fn listed<Each: Decode>(&self) -> Result<Vec<Each>, JsonFailure> {
        let letters: Vec<char> = self.0.as_ref().chars().collect();
        let opened = letters.iter().position(|letter| *letter == '[');
        let closed = letters.iter().rposition(|letter| *letter == ']');
        let list = opened.zip(closed).and_then(|(start, end)| letters.get(start..=end));
        Json::read(&Text::new(list.unwrap_or_default().iter().collect()))
    }
}

impl Prompt {
    #[must_use]
    pub fn calls(said: &Text) -> Count {
        Count::shared(Count::of(said.as_ref().bytes()), Count::new(2_000_000))
    }
}
