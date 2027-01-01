use std::string::FromUtf8Error;

use file_ports::{Location, Text};
use git_ports::Repository;
use machine::Write;
use machine_derive::Request;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Agent {
    label: &'static str,
    program_arguments: Vec<String>,
    start_interval: u32,
    environment_variables: Searched,
    #[serde(skip)]
    file: Location,
    #[serde(skip)]
    folder: Location,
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

impl Agent {
    const INTERVAL: u32 = 60;
    const RETIRED: &'static str = "design.reconcile.plist";

    #[must_use]
    pub fn installing(repository: &Repository, path: Location, folder: Location) -> Agent {
        let from = format!("https://github.com/{repository}");
        let words = ["cargo", "install", "--locked", "--git", &from, "--branch", "main", "lint"];
        Agent::running("design.install", &words, path, folder)
    }

    #[must_use]
    pub fn clearing(workspace: &Location, checkout: &Location, path: Location, folder: Location) -> Agent {
        let [placed, cleared] = [workspace, checkout].map(|place| place.display().to_string());
        Agent::running("design.worktrees", &["design", "--workspace", &placed, "worktrees", &cleared], path, folder)
    }

    #[must_use]
    pub fn ending(harness: &Location, path: Location, folder: Location) -> Agent {
        let silent = format!("/usr/bin/find {}/*/*/tasks/ -name '*.output' -mmin +20", harness.display());
        let grouped = "xargs lsof -a -d 1 -F g | sed -n 's/^g/-/p' | sort -u";
        let line = format!("{silent} | {grouped} | xargs kill -TERM --");
        Agent::running("design.silent", &["/bin/sh", "-c", &line], path, folder)
    }

    pub fn written(&self) -> Result<Write, Unlisted> {
        let mut listed = Vec::new();
        plist::to_writer_xml(&mut listed, self)?;
        Ok(Write::new(self.file.clone(), Text::new(String::from_utf8(listed)?)))
    }

    #[must_use]
    pub fn loaded(&self) -> AgentLoad {
        AgentLoad { agent: self.file.clone(), directory: self.folder.clone() }
    }

    #[must_use]
    pub fn unloaded(&self) -> AgentUnload {
        AgentUnload { agent: self.file.clone(), directory: self.folder.clone() }
    }

    #[must_use]
    pub fn retired(folder: Location) -> AgentUnload {
        AgentUnload { agent: folder.join(Agent::RETIRED), directory: folder }
    }

    fn running(label: &'static str, words: &[&str], path: Location, folder: Location) -> Agent {
        Agent {
            file: folder.join(format!("{label}.plist")),
            folder,
            label,
            program_arguments: ["/usr/bin/env"].iter().chain(words).map(|word| (*word).to_owned()).collect(),
            start_interval: Agent::INTERVAL,
            environment_variables: Searched { path },
        }
    }
}
