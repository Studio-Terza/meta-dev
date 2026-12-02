use std::path::PathBuf;

use design_messages::{CommitSha, PullNumber};
use gh_ports::Landed;
use git_ports::Branch;
use grammar::git::Worktree;
use grammar::shell::Plain;
use invariants::Ignoring;

use file_ports::Files;
use store_ports::Store;

use super::super::super::Ground;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place, ShellLine};
use newtype::Wrapping;

#[derive(Debug, serde::Deserialize)]
pub struct Used {
    cwd: Given,
    #[serde(flatten)]
    tool: Tool,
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

impl Used {
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    pub fn directory(&self) -> &Given {
        &self.cwd
    }
}

impl Input {
    pub fn merged<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>) -> Option<PullNumber> {
        self.plain()?.merges().iter().find_map(|merged| ground.merged(merged))
    }

    pub fn pushed<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>, cwd: &Place) -> Vec<Place> {
        let pushes = self.plain().map_or_default(|plain| plain.pushes().to_vec());
        pushes.iter().filter_map(|pushed| ground.directed(cwd, pushed.directory())).map(|at| at.normalised()).collect()
    }

    fn plain(&self) -> Option<Plain> {
        Plain::read(self.command.as_ref()?.inner()).ignoring(Ignored::Unplain)
    }
}

impl Edited {
    pub fn file(&self) -> &Given {
        &self.file_path
    }
}

impl Checkout {
    pub fn found(landed: &Landed, checkouts: impl IntoIterator<Item = Checkout>) -> Option<Checkout> {
        checkouts.into_iter().find_map(|checkout| checkout.on(landed.branch()))
    }

    pub fn pushed(&self, landed: &Landed) -> Option<&Checkout> {
        (self.head == Some(landed.head())).then_some(self)
    }

    pub fn new<F: Files, S: Store>(listed: &Worktree<'_>, ground: &Ground<'_, F, S>) -> Checkout {
        Checkout {
            path: ground.resolved(&Given::new(PathBuf::from(listed.path()))),
            head: listed.head().and_then(|head| head.parse().ignoring(Ignored::Unheaded)),
            branch: listed.branch().map(Branch::from),
        }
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
