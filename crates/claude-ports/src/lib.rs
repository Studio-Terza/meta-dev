#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;
use std::marker::PhantomData;
use std::vec::IntoIter;

use file_ports::Location;
use json_derive::{Foreign, Shaped};
use json_ports::{Decode, Grammar, Json, JsonFailure, Shaped};
use machine_derive::Request;
use newtype::Wrapping;
use timer_ports::Timeout;
use transcript_ports::SessionId;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", "--output-format", "json", "--json-schema", Listed::<Item>::schema(), "--setting-sources", "user",
        "--strict-mcp-config", "--tools", "", "--effort", "low", "--model", model,
    ),
    fed = said,
    timeout = 300,
    answer = heard(Listed<Item>),
    failed,
)]
pub struct Prompt<Item: Decode + Shaped> {
    said: String,
    model: Model,
    directory: Location,
    listing: PhantomData<Item>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", "--output-format", "json", "--json-schema", Listed::<Item>::schema(), "--setting-sources", "user",
        "--strict-mcp-config", "--tools", "", "--effort", "low", "--model", model,
    ),
    fed = said,
    timeout = 900,
    answer = heard(Listed<Item>),
    failed,
)]
pub struct Long<Item: Decode + Shaped> {
    said: String,
    model: Model,
    directory: Location,
    listing: PhantomData<Item>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", <&str>::from(opened), opened.session(), "--model", model,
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

#[derive(strum::IntoStaticStr, Clone, Debug, PartialEq, Eq)]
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

#[derive(Foreign, Shaped, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Listed<Item> {
    listed: Vec<Item>,
}

#[derive(Debug, thiserror::Error)]
pub enum Unreplied {
    #[error("claude's output is not its JSON result")]
    Malformed(#[from] JsonFailure),
    #[error("claude's result is not a success")]
    Unsucceeded,
    #[error("claude's result is an error")]
    Errored,
    #[error("claude's result holds no list in the asked schema")]
    Unlisted,
}

#[derive(Debug, serde::Deserialize)]
struct Envelope<Item> {
    subtype: Subtype,
    #[serde(default)]
    is_error: Flagged,
    structured_output: Option<Listed<Item>>,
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

impl<Item: Decode + Shaped> Prompt<Item> {
    pub fn new(shown: &impl fmt::Display, model: Model, directory: &Location) -> Prompt<Item> {
        Prompt { said: shown.to_string(), model, directory: directory.clone(), listing: PhantomData }
    }
}

impl<Item: Decode + Shaped> Long<Item> {
    pub fn new(shown: &impl fmt::Display, model: Model, directory: &Location) -> Long<Item> {
        Long { said: shown.to_string(), model, directory: directory.clone(), listing: PhantomData }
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
    fn session(&self) -> &SessionId {
        match self {
            Opened::Fresh(session) | Opened::Resumed(session) => session,
        }
    }
}

impl<Item: Decode> Grammar for Listed<Item> {
    type Unread = Unreplied;

    fn parsed(printed: &str) -> Result<Listed<Item>, Unreplied> {
        let envelope: Envelope<Item> = Json::read(printed)?;
        match (envelope.is_error, envelope.subtype) {
            (Flagged::Error, _subtype) => Err(Unreplied::Errored),
            (Flagged::Result, Subtype::Success) => envelope.structured_output.ok_or(Unreplied::Unlisted),
            (Flagged::Result, Subtype::Other) => Err(Unreplied::Unsucceeded),
        }
    }
}

impl<Item> IntoIterator for Listed<Item> {
    type Item = Item;
    type IntoIter = IntoIter<Item>;

    fn into_iter(self) -> IntoIter<Item> {
        self.listed.into_iter()
    }
}
