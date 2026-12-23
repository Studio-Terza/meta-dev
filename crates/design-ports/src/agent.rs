use file_ports::{Bytes, Location, Text, Untexted};
use machine_derive::Request;
use plist::{Error, to_writer_xml};
use toml_derive::Configured;
use toml_ports::{Configured, Unread};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Agent {
    label: Label,
    program_arguments: Vec<Word>,
    start_interval: Interval,
    working_directory: Location,
    environment_variables: Searched,
}

#[derive(strum::Display, strum::IntoStaticStr, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(into = "&'static str")]
pub enum Label {
    #[strum(serialize = "design.reconcile")]
    Reconcile,
}

#[derive(strum::IntoStaticStr, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(into = "&'static str")]
enum Fixed {
    #[strum(serialize = "/usr/bin/env")]
    Env,
    #[strum(serialize = "design")]
    Design,
    #[strum(serialize = "--workspace")]
    Workspace,
    #[strum(serialize = "reconcile")]
    Reconcile,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
struct Interval(u32);

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("agent.toml")]
struct Pace {
    interval: Interval,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum Word {
    Fixed(Fixed),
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
    Unwritten(#[from] Unwritten),
    #[error("the launch agent's property list is not UTF-8: {0}")]
    Unencoded(#[from] Untexted),
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Unwritten(#[from] Error);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "launchctl", words("unload", agent), timeout = 30, answer = ran)]
pub struct AgentUnload {
    pub agent: Location,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "launchctl", words("load", "-w", agent), timeout = 30, answer = ran)]
pub struct AgentLoad {
    pub agent: Location,
    pub directory: Location,
}

impl Agent {
    pub fn reconciling(workspace: Location, path: Location) -> Result<Agent, Unread> {
        let words = [Word::Fixed(Fixed::Env), Word::Fixed(Fixed::Design), Word::Fixed(Fixed::Workspace)];
        let arguments = words.into_iter().chain([Word::Placed(workspace.clone()), Word::Fixed(Fixed::Reconcile)]);
        Ok(Agent {
            label: Label::Reconcile,
            program_arguments: arguments.collect(),
            start_interval: Pace::configured()?.interval,
            working_directory: workspace,
            environment_variables: Searched { path },
        })
    }

    pub fn listed(&self) -> Result<Text, Unlisted> {
        let mut written = Vec::new();
        to_writer_xml(&mut written, self).map_err(Unwritten::from)?;
        Ok(Text::try_from(&Bytes::new(written))?)
    }
}
