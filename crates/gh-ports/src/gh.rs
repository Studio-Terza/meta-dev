use std::path::PathBuf;

use dispatch_ports::{Call, Printed};
use json_ports::{Decode, Json, JsonFailure};
use timer_ports::Deadline;

#[derive(Debug, thiserror::Error)]
pub enum Unread {
    #[error("gh did not finish with output")]
    Unrun,
    #[error("gh printed no JSON of the asked shape: {0}")]
    Malformed(#[from] JsonFailure),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Gh;

impl Gh {
    const PROGRAM: &'static str = "gh";
    pub(crate) const API: &'static str = "api";
    pub(crate) const BASE: &'static str = "main";
    pub(crate) const REPOSITORY: &'static str = "repos/{owner}/{repo}";

    pub(crate) fn call(words: &[&str], directory: PathBuf, deadline: Deadline) -> Call {
        Call::new(Gh::PROGRAM, words.iter().map(|word| (*word).to_owned()).collect(), directory, deadline)
    }

    pub(crate) fn decoded<Read: Decode>(printed: Option<&Printed>) -> Result<Read, Unread> {
        Ok(Json::read(printed.ok_or(Unread::Unrun)?.as_ref())?)
    }
}
