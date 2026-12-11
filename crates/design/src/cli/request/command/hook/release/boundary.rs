use file_ports::Location;

use gh_ports::{CommitSha, PullNumber};
use git_ports::Branch;
use grammar::git::Worktree;
use grammar::shell::{Plain, Reach};
use invariants::Ignoring;
use json_ports::{JsonFailure, Raw};

use super::super::super::Ground;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place, ShellLine};
use newtype::Wrapping;

#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Raw")]
pub struct Used {
    cwd: Given,
    tool: Tool,
}

#[derive(Debug, serde::Deserialize)]
struct Where {
    cwd: Given,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "tool_name", content = "tool_input")]
pub enum Tool {
    Bash(Input),
    Edit(Edited),
    MultiEdit(Edited),
    Write(Edited),
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct Input {
    #[serde(default)]
    command: Option<ShellLine>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Edited {
    file_path: Given,
}

#[derive(Debug)]
pub struct Checkout {
    path: Place,
    head: Option<CommitSha>,
    branch: Option<Branch>,
}

impl TryFrom<Raw> for Used {
    type Error = JsonFailure;

    fn try_from(raw: Raw) -> Result<Used, JsonFailure> {
        let Where { cwd } = raw.decoded()?;
        Ok(Used { cwd, tool: raw.decoded()? })
    }
}

impl Used {
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    pub fn directory(&self) -> &Given {
        &self.cwd
    }
}

impl Input {
    pub fn merged(&self, ground: &Ground) -> Option<PullNumber> {
        self.plain()?.merges().iter().find_map(|merged| ground.merged(merged))
    }

    pub fn pushed(&self, ground: &Ground, cwd: &Place) -> Vec<Place> {
        let pushes = self.plain().map_or_default(|plain| plain.pushes().to_vec());
        let directed = pushes.iter().filter_map(|pushed| pushed.made(|directory| ground.directed(cwd, directory)));
        directed.map(|at| at.normalised()).collect()
    }

    fn plain(&self) -> Option<Plain> {
        Plain::read(self.command.as_ref()?.inner(), Reach::Plain).ignoring(Ignored::Unplain)
    }
}

impl Edited {
    pub fn file(&self) -> &Given {
        &self.file_path
    }
}

impl Checkout {
    pub fn new(listed: &Worktree<'_>, ground: &Ground) -> Checkout {
        listed.made(|path, head, branch| Checkout {
            path: ground.resolved(&Given::new(Location::from(path))),
            head: head.and_then(|sha| sha.parse().ignoring(Ignored::Unheaded)),
            branch: branch.map(Branch::from),
        })
    }

    pub fn on(self, branch: &Branch) -> Option<Checkout> {
        (self.branch.as_ref() == Some(branch)).then_some(self)
    }

    pub fn head(&self) -> Option<CommitSha> {
        self.head
    }
}

impl Checkout {
    pub fn place(&self) -> &Place {
        &self.path
    }
}
