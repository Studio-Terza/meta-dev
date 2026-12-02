use std::path::{Path, PathBuf};

use design_messages::{CommitSha, PullNumber};
use grammar::git::Worktree;
use grammar::shell::Plain;
use invariants::Ignoring;

use file_ports::Files;
use store_ports::Store;

use super::super::super::Ground;
use super::super::subagent::Branch;
use crate::cli::request::ignored::Ignored;

#[derive(Debug, serde::Deserialize)]
pub struct Used {
    cwd: PathBuf,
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
    command: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Edited {
    file_path: PathBuf,
}

#[derive(Debug, serde::Deserialize)]
pub struct Landed {
    state: State,
    #[serde(rename = "headRefName")]
    branch: Branch,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    #[serde(rename = "MERGED")]
    Merged,
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "CLOSED")]
    Closed,
}

#[derive(Debug)]
pub struct Checkout {
    path: PathBuf,
    head: Option<CommitSha>,
    branch: Option<Branch>,
}

impl Used {
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    pub fn directory(&self) -> &Path {
        &self.cwd
    }
}

impl Input {
    pub fn merged<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>) -> Option<PullNumber> {
        let command = self.command.as_deref()?;
        let plain = Plain::read(command).ignoring(Ignored::Unplain)?;
        plain.merges().iter().find_map(|merged| ground.merged(merged))
    }
}

impl AsRef<Path> for Edited {
    fn as_ref(&self) -> &Path {
        &self.file_path
    }
}

impl Landed {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    pub fn found(&self, checkouts: impl IntoIterator<Item = Checkout>) -> Option<Checkout> {
        checkouts.into_iter().find_map(|checkout| checkout.on(&self.branch))
    }

    pub fn pushed<'checkout>(&self, checkout: &'checkout Checkout) -> Option<&'checkout Checkout> {
        (checkout.head == Some(self.head)).then_some(checkout)
    }
}

impl Checkout {
    pub fn new<F: Files, S: Store>(listed: &Worktree<'_>, ground: &Ground<'_, F, S>) -> Checkout {
        Checkout {
            path: ground.resolved(Path::new(listed.path())),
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

impl AsRef<Path> for Checkout {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}
