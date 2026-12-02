#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;
use std::path::PathBuf;

use dispatch_ports::{Call, Command, Ran};
use json_ports::{Json, JsonFailure};
use port_core::Request;
use timer_ports::Deadline;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Result<Reply, Unreplied>)]
pub struct Prompt(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply(String);

#[derive(Debug, thiserror::Error)]
pub enum Unreplied {
    #[error("claude did not finish with output")]
    Unrun,
    #[error("claude's output is not its JSON result: {0}")]
    Malformed(#[from] JsonFailure),
    #[error("claude's result is not a success")]
    Unsucceeded,
}

#[derive(Debug, serde::Deserialize)]
struct Envelope {
    subtype: Subtype,
    result: Option<String>,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Subtype {
    #[serde(rename = "success")]
    Success,
    #[serde(other)]
    Other,
}

impl Prompt {
    const PROGRAM: &'static str = "claude";
    const ASKED: [&'static str; 10] = [
        "-p",
        "--output-format",
        "json",
        "--setting-sources",
        "user",
        "--strict-mcp-config",
        "--tools",
        "",
        "--model",
        "haiku",
    ];
}

impl Command for Prompt {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let asked = Prompt::ASKED.map(str::to_owned).to_vec();
        Call::new(Prompt::PROGRAM, asked, directory, deadline).fed(self.0.clone())
    }

    fn answer(ran: Option<&Ran>) -> Result<Reply, Unreplied> {
        ran.and_then(Ran::succeeded).ok_or(Unreplied::Unrun).and_then(Reply::read)
    }
}

impl<Shown: fmt::Display> From<&Shown> for Prompt {
    fn from(shown: &Shown) -> Prompt {
        Prompt(shown.to_string())
    }
}

impl Reply {
    fn read(printed: &impl AsRef<str>) -> Result<Reply, Unreplied> {
        let envelope: Envelope = Json::read(printed.as_ref())?;
        (envelope.subtype == Subtype::Success)
            .then_some(envelope.result)
            .flatten()
            .map(Reply)
            .ok_or(Unreplied::Unsucceeded)
    }
}

impl AsRef<str> for Reply {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
