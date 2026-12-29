use std::collections::BTreeSet;
use std::ffi::OsStr;

use file_ports::{Location, Naming, Root, Text};
use gh_ports::{
    BodyEdit, BranchUpdate, CheckedOutPull, ChecksList, ClosedPulls, CommitSha, Compare, Diff, MainHead,
    MutantsDispatch, OpenPulls, PullBody, PullDiff, PullFiles, PullHead, PullList, PullMerge, PullNumber, RecentRuns,
    Repository, Run, RunAttempt, RunCancel, RunId, RunList,
};
use git_ports::{Blame, Branch, BranchDelete, Checkout, Fetch, Log, WorktreeAdd, WorktreeList, WorktreeRemove};
use invariants::Ignoring;
use json_ports::Decode;
use machine::{Answered, Asked, Read, Refusal, Request};
use timer_ports::Wall;
use toml_ports::Toml;

use super::command::{Filing, Seizing};
use super::ignored::Ignored;
use super::typed::Typed;

#[derive(Debug, Default, serde::Deserialize)]
pub struct Configured {
    checkout: Option<Location>,
    repository: Option<Repository>,
    queue: Option<Location>,
    specs: Option<Location>,
}

#[derive(Debug)]
pub struct Local {
    home: Root,
    configured: Configured,
}

#[derive(Debug)]
pub struct Locals {
    home: Root,
    read: Read,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    checkout: Location,
    repository: Repository,
}

impl Locals {
    pub fn new(file: Location, home: Root) -> Locals {
        Locals { home, read: Read::new(file) }
    }

    pub fn local(&self, read: Result<Text, Refusal>) -> Local {
        let text = read.ignoring(Ignored::Unconfigured);
        let configured = text.and_then(|written| Toml::read(written.read()).ignoring(Ignored::Unconfigured));
        Local { home: self.home.clone(), configured: configured.unwrap_or_default() }
    }
}

impl Request for Locals {
    type Answer = Local;

    fn asked(&self, now: Wall) -> Vec<Asked> {
        self.read.asked(now)
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Local {
        self.local(self.read.heard(answered, now))
    }
}

impl Local {
    const SPEC: &'static str = "toml";

    pub fn origin(&self) -> Option<Origin> {
        let repository = self.configured.repository.clone()?;
        self.configured.checkout.as_ref().map(|checkout| Origin::new(self.home.joined(checkout), repository))
    }

    pub fn merging(&self, cwd: Location, repository: Repository) -> Origin {
        let checkout = self.configured.checkout.as_ref();
        Origin::new(checkout.map_or(cwd, |configured| self.home.joined(configured)), repository)
    }

    pub fn filing(&self, checkout: &Location) -> Filing {
        Filing::new(self.seizing(), self.home.relative(checkout))
    }

    pub fn typed(&self, file: &Location) -> Option<Typed> {
        let folder = self.configured.specs.as_ref().map(|specs| self.home.joined(specs));
        let beside = folder.is_some_and(|specs| file.parent() == Some(specs));
        if self.queue().as_ref() == Some(file) {
            Some(Typed::Queue)
        } else {
            let spec = beside && file.name(Naming::Extension) == Some(OsStr::new(Local::SPEC));
            spec.then_some(Typed::Spec)
        }
    }

    pub fn seizing(&self) -> Option<Seizing> {
        self.queue().map(Seizing::new)
    }

    pub fn reading(&self) -> Option<Read> {
        self.queue().map(Read::new)
    }

    pub fn specced(&self) -> Option<&Local> {
        self.configured.specs.as_ref().map(|_specs| self)
    }

    pub fn reads(&self, specs: &BTreeSet<Location>) -> Vec<Read> {
        let folder = self.configured.specs.as_ref().map(|configured| self.home.below(configured));
        folder.map_or_default(|at| specs.iter().map(|spec| Read::new(at.joined(spec))).collect())
    }

    fn queue(&self) -> Option<Location> {
        self.configured.queue.as_ref().map(|queue| self.home.joined(queue))
    }
}

impl Origin {
    #[must_use]
    pub fn new(checkout: Location, repository: Repository) -> Origin {
        Origin { checkout, repository }
    }

    pub fn filing(&self, local: &Local) -> Filing {
        local.filing(&self.checkout)
    }

    pub fn main(&self) -> MainHead {
        MainHead::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn open<Listed: Decode>(&self) -> OpenPulls<Listed> {
        OpenPulls::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn closed<Listed: Decode>(&self) -> ClosedPulls<Listed> {
        ClosedPulls::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn listed<Listed: Decode>(&self) -> PullList<Listed> {
        PullList::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn recent<Listed: Decode>(&self) -> RecentRuns<Listed> {
        RecentRuns::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn head<Viewed: Decode>(&self, pull: PullNumber) -> PullHead<Viewed> {
        PullHead::new(pull, self.repository.clone(), self.checkout.clone())
    }

    pub fn files<Viewed: Decode>(&self, pull: PullNumber) -> PullFiles<Viewed> {
        PullFiles::new(pull, self.repository.clone(), self.checkout.clone())
    }

    pub fn checks(&self, pull: PullNumber) -> ChecksList {
        ChecksList::new(pull, self.repository.clone(), self.checkout.clone())
    }

    pub fn diff(&self, pull: PullNumber) -> PullDiff {
        PullDiff::new(pull, self.repository.clone(), self.checkout.clone())
    }

    pub fn updating(&self, pull: PullNumber) -> BranchUpdate {
        BranchUpdate::new(pull, self.repository.clone(), self.checkout.clone())
    }

    pub fn cancelling(&self, run: RunId) -> RunCancel {
        RunCancel::new(run, self.repository.clone(), self.checkout.clone())
    }

    pub fn merging(&self, pull: PullNumber, head: CommitSha) -> PullMerge {
        PullMerge::new(pull, head, self.repository.clone(), self.checkout.clone())
    }

    pub fn dispatching(&self, branch: Branch, pull: PullNumber) -> MutantsDispatch {
        MutantsDispatch::new(branch, pull, self.repository.clone(), self.checkout.clone())
    }

    pub fn behind(&self, head: CommitSha) -> Compare {
        Compare::Behind { head, repository: self.repository.clone(), directory: self.checkout.clone() }
    }

    pub fn ahead(&self, head: CommitSha) -> Compare {
        Compare::Ahead { head, repository: self.repository.clone(), directory: self.checkout.clone() }
    }

    pub fn checked_out<Viewed: Decode>(&self, branch: Branch) -> CheckedOutPull<Viewed> {
        CheckedOutPull::new(branch, self.repository.clone(), self.checkout.clone())
    }

    pub fn editing(&self, pull: PullNumber, body: PullBody) -> BodyEdit {
        BodyEdit::new(pull, body, self.repository.clone(), self.checkout.clone())
    }

    pub fn runs(&self, commit: CommitSha) -> RunList {
        RunList::new(commit, self.repository.clone(), self.checkout.clone())
    }

    pub fn earlier(&self, runs: &[Run]) -> Vec<RunAttempt> {
        runs.iter().flat_map(|run| run.earlier(&self.repository, &self.checkout)).collect()
    }

    pub fn fetch(&self) -> Fetch {
        Fetch::new(self.checkout.clone())
    }

    pub fn worktrees(&self) -> WorktreeList {
        WorktreeList::new(self.checkout.clone())
    }

    pub fn adding(&self, checkout: Location) -> WorktreeAdd {
        WorktreeAdd::new(checkout, self.checkout.clone())
    }

    pub fn removing(&self, checkout: Location) -> WorktreeRemove {
        WorktreeRemove::Forced { checkout, directory: self.checkout.clone() }
    }

    pub fn deleting(&self, checkout: &Checkout) -> BranchDelete {
        checkout.deletion(self.checkout.clone())
    }

    pub fn log(&self, commit: CommitSha) -> Log {
        Log::new(commit, self.checkout.clone())
    }

    pub fn blames(&self, diff: Diff, base: CommitSha) -> Vec<Blame> {
        diff.blames(base, &self.checkout).collect()
    }
}
