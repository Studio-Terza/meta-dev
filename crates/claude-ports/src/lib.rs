#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;
use std::path::{Path, PathBuf};

use dispatch_ports::{Heard, Printed};
use json_ports::{Json, JsonFailure};
use machine::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "claude",
    words(
        "-p", "--output-format", "json", "--setting-sources", "user", "--strict-mcp-config",
        "--tools", "", "--model", "haiku",
    ),
    fed = said,
    timeout = 120,
    answer = heard(Reply),
)]
pub struct Prompt {
    said: String,
    directory: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply(String);

#[derive(Debug, thiserror::Error)]
pub enum Unreplied {
    #[error("claude's output is not its JSON result")]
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
    pub fn new(shown: &impl fmt::Display, directory: &Path) -> Prompt {
        Prompt { said: shown.to_string(), directory: directory.to_path_buf() }
    }
}

impl Heard for Reply {
    type Unheard = Unreplied;

    fn heard(printed: &Printed) -> Result<Reply, Unreplied> {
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
