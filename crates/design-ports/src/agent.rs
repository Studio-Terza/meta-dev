use std::string::FromUtf8Error;

use file_ports::{Location, Text};
use machine_derive::Request;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Agent {
    label: &'static str,
    program_arguments: Vec<Word>,
    start_interval: u32,
    working_directory: Location,
    environment_variables: Searched,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum Word {
    Fixed(&'static str),
    Placed(Location),
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Searched {
    #[serde(rename = "PATH")]
    path: Location,
}

#[derive(Debug, thiserror::Error)]
pub enum Unlisted {
    #[error("the launch agent does not write as a property list: {0}")]
    Unwritten(#[from] plist::Error),
    #[error("the launch agent's property list is not UTF-8: {0}")]
    Unencoded(#[from] FromUtf8Error),
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "launchctl", words("unload", agent.display()), timeout = 30, answer = ran)]
pub struct AgentUnload {
    agent: Location,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "launchctl", words("load", "-w", agent.display()), timeout = 30, answer = ran)]
pub struct AgentLoad {
    agent: Location,
    directory: Location,
}

impl AgentUnload {
    #[must_use]
    pub fn new(agent: Location, directory: Location) -> AgentUnload {
        AgentUnload { agent, directory }
    }
}

impl AgentLoad {
    #[must_use]
    pub fn new(agent: Location, directory: Location) -> AgentLoad {
        AgentLoad { agent, directory }
    }
}

impl Agent {
    pub const LABEL: &'static str = "design.reconcile";
    const INTERVAL: u32 = 60;

    #[must_use]
    pub fn reconciling(workspace: Location, path: Location) -> Agent {
        let words = [Word::Fixed("/usr/bin/env"), Word::Fixed("design"), Word::Fixed("--workspace")];
        let arguments = words.into_iter().chain([Word::Placed(workspace.clone()), Word::Fixed("reconcile")]);
        Agent {
            label: Agent::LABEL,
            program_arguments: arguments.collect(),
            start_interval: Agent::INTERVAL,
            working_directory: workspace,
            environment_variables: Searched { path },
        }
    }

    pub fn listed(&self) -> Result<Text, Unlisted> {
        let mut written = Vec::new();
        plist::to_writer_xml(&mut written, self)?;
        Ok(Text::new(String::from_utf8(written)?))
    }
}
