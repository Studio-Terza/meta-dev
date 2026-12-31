use std::string::FromUtf8Error;

use file_ports::{Location, Text};
use git_ports::Repository;
use machine_derive::Request;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Agent {
    label: &'static str,
    program_arguments: Vec<String>,
    start_interval: u32,
    environment_variables: Searched,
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
#[request(program = "launchctl", words("unload", "-w", agent.display()), timeout = 30, answer = ran)]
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
    const INTERVAL: u32 = 60;
    const RETIRED: &'static str = "design.reconcile";

    #[must_use]
    pub fn installing(repository: &Repository, path: Location) -> Agent {
        let from = format!("https://github.com/{repository}");
        let words = ["cargo", "install", "--locked", "--git", &from, "--branch", "main", "lint"];
        Agent::running("design.install", &words, path)
    }

    #[must_use]
    pub fn clearing(workspace: &Location, checkout: &Location, path: Location) -> Agent {
        let [placed, cleared] = [workspace, checkout].map(|place| place.display().to_string());
        Agent::running("design.worktrees", &["design", "--workspace", &placed, "worktrees", &cleared], path)
    }

    #[must_use]
    pub fn ending(harness: &Location, path: Location) -> Agent {
        let silent = format!("/usr/bin/find {}/*/*/tasks/ -name '*.output' -mmin +20", harness.display());
        let grouped = "xargs lsof -a -d 1 -F g | sed -n 's/^g/-/p' | sort -u";
        let line = format!("{silent} | {grouped} | xargs kill -TERM --");
        Agent::running("design.silent", &["/bin/sh", "-c", &line], path)
    }

    pub fn listed(&self) -> Result<Text, Unlisted> {
        let mut written = Vec::new();
        plist::to_writer_xml(&mut written, self)?;
        Ok(Text::new(String::from_utf8(written)?))
    }

    #[must_use]
    pub fn file(&self, folder: &Location) -> Location {
        Agent::named(self.label, folder)
    }

    #[must_use]
    pub fn retired(folder: &Location) -> Location {
        Agent::named(Agent::RETIRED, folder)
    }

    fn named(label: &str, folder: &Location) -> Location {
        folder.join(format!("{label}.plist"))
    }

    fn running(label: &'static str, words: &[&str], path: Location) -> Agent {
        Agent {
            label,
            program_arguments: ["/usr/bin/env"].iter().chain(words).map(|word| (*word).to_owned()).collect(),
            start_interval: Agent::INTERVAL,
            environment_variables: Searched { path },
        }
    }
}
