use std::path::{Path, PathBuf};

use design_messages::{CommitSha, PullNumber};
use grammar::Grammar;
use grammar::git::{MergeCommand, Worktree};
use invariants::Ignoring;

use file_ports::Files;
use store_ports::Store;

use super::super::super::Ground;
use super::super::subagent::Branch;
use crate::cli::request::ignored::Ignored;

#[derive(Debug, serde::Deserialize)]
pub struct Used {
    cwd: PathBuf,
    #[serde(default)]
    tool_input: Input,
}

#[derive(Debug, Default, serde::Deserialize)]
struct Input {
    #[serde(default)]
    command: Merge,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "Option<String>")]
struct Merge(Option<PullNumber>);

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
    pub fn merged(&self) -> Option<PullNumber> {
        self.tool_input.command.0
    }

    pub fn directory(&self) -> &Path {
        &self.cwd
    }
}

impl From<Option<String>> for Merge {
    fn from(command: Option<String>) -> Merge {
        Merge(command.as_deref().and_then(MergeCommand::read).map(|merge| PullNumber::new(merge.pull())))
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
        checkouts.into_iter().find(|checkout| checkout.branch.as_ref() == Some(&self.branch))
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
}

impl AsRef<Path> for Checkout {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}
