use std::path::PathBuf;

use dispatch_ports::{Call, Command, Printed, Ran};
use grammar::git::Worktrees;
use port_core::Request;
use timer_ports::Deadline;

use crate::Branch;

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct Fetch;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct WorktreeAdd {
    checkout: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct WorktreeRemove {
    removed: Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Removed {
    Here,
    Forced(PathBuf),
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Option<Listing>)]
pub struct WorktreeList;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing(Printed);

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Option<Status>)]
pub struct StatusShort;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Clean,
    Dirty,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct BranchDelete {
    branch: Branch,
}

#[derive(Clone, Copy, Debug)]
struct Git;

impl Git {
    const PROGRAM: &'static str = "git";
    const HERE: &'static str = ".";
    const MAIN: &'static str = "origin/main";

    fn call(words: &[&str], directory: PathBuf, deadline: Deadline) -> Call {
        Call::new(Git::PROGRAM, words.iter().map(|word| (*word).to_owned()).collect(), directory, deadline)
    }
}

impl Command for Fetch {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        Git::call(&["fetch", "origin", "main"], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}

impl WorktreeAdd {
    #[must_use]
    pub fn new(checkout: PathBuf) -> WorktreeAdd {
        WorktreeAdd { checkout }
    }
}

impl Command for WorktreeAdd {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let checkout = self.checkout.to_string_lossy();
        Git::call(&["worktree", "add", "--detach", &checkout, Git::MAIN], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}

impl WorktreeRemove {
    #[must_use]
    pub fn here() -> WorktreeRemove {
        WorktreeRemove { removed: Removed::Here }
    }

    #[must_use]
    pub fn forced(checkout: PathBuf) -> WorktreeRemove {
        WorktreeRemove { removed: Removed::Forced(checkout) }
    }
}

impl Command for WorktreeRemove {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        match &self.removed {
            Removed::Here => Git::call(&["worktree", "remove", Git::HERE], directory, deadline),
            Removed::Forced(checkout) => {
                Git::call(&["worktree", "remove", "--force", &checkout.to_string_lossy()], directory, deadline)
            }
        }
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}

impl Command for WorktreeList {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        Git::call(&["worktree", "list", "--porcelain"], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Listing> {
        ran.and_then(Ran::succeeded).cloned().map(Listing)
    }
}

impl Listing {
    #[must_use]
    pub fn worktrees(&self) -> Worktrees<'_> {
        Worktrees::from(self.0.as_ref())
    }
}

impl Command for StatusShort {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        Git::call(&["status", "--short"], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Status> {
        ran.and_then(Ran::succeeded)
            .map(|printed| if AsRef::<str>::as_ref(printed).is_empty() { Status::Clean } else { Status::Dirty })
    }
}

impl BranchDelete {
    #[must_use]
    pub fn new(branch: Branch) -> BranchDelete {
        BranchDelete { branch }
    }
}

impl Command for BranchDelete {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        Git::call(&["branch", "-D", &self.branch.to_string()], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}
