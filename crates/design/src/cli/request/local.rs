use file_ports::Text;
use gh_ports::{
    BodyEdit, BranchUpdate, CheckedOutPull, ChecksList, ClosedPulls, CommitSha, Compare, Diff, MainHead,
    MutantsDispatch, OpenPulls, PullBody, PullDiff, PullFiles, PullHead, PullList, PullMerge, PullNumber, RecentRuns,
    Repository, Run, RunAttempt, RunCancel, RunId, RunList,
};
use git_ports::{Blame, Branch, BranchDelete, Checkout, Fetch, Log, WorktreeAdd, WorktreeList, WorktreeRemove};
use invariants::Ignoring;
use json_ports::Decode;
use machine::Refusal;
use newtype::Wrapping;
use toml_ports::{Toml, TomlFailure};

use super::ignored::Ignored;
use super::place::{Given, Place};

#[derive(Debug, Default, serde::Deserialize)]
pub struct Local {
    checkout: Option<Given>,
    repository: Option<Repository>,
    queue: Option<Given>,
    specs: Option<Given>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    checkout: Place,
    repository: Repository,
}

impl Local {
    pub fn heard(read: Result<Text, Refusal>) -> Local {
        let text = read.ignoring(Ignored::Unconfigured);
        text.and_then(|written| Local::read(&written).ignoring(Ignored::Unconfigured)).unwrap_or_default()
    }

    pub fn read(text: &Text) -> Result<Local, TomlFailure> {
        Toml::read(text.read())
    }

    pub fn origin(&self, home: &Place) -> Option<Origin> {
        let repository = self.repository.clone()?;
        self.checkout.as_ref().map(|checkout| Origin::new(home.joined(checkout), repository))
    }

    pub fn merging(&self, home: &Place, cwd: Place, repository: Repository) -> Origin {
        Origin::new(self.checkout.as_ref().map_or(cwd, |checkout| home.joined(checkout)), repository)
    }

    pub fn queue(&self, home: &Place) -> Option<Place> {
        self.queue.as_ref().map(|queue| home.joined(queue))
    }

    pub fn specs(&self, home: &Place) -> Option<Place> {
        self.specs.as_ref().map(|specs| home.joined(specs))
    }
}

impl Origin {
    #[must_use]
    pub fn new(checkout: Place, repository: Repository) -> Origin {
        Origin { checkout, repository }
    }

    pub fn rendered(&self, home: &Place) -> Given {
        self.checkout.rendered(home)
    }

    pub fn main(&self) -> MainHead {
        MainHead::new(self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn open<Listed: Decode>(&self) -> OpenPulls<Listed> {
        OpenPulls::new(self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn closed<Listed: Decode>(&self) -> ClosedPulls<Listed> {
        ClosedPulls::new(self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn listed<Listed: Decode>(&self) -> PullList<Listed> {
        PullList::new(self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn recent<Listed: Decode>(&self) -> RecentRuns<Listed> {
        RecentRuns::new(self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn head<Viewed: Decode>(&self, pull: PullNumber) -> PullHead<Viewed> {
        PullHead::new(pull, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn files<Viewed: Decode>(&self, pull: PullNumber) -> PullFiles<Viewed> {
        PullFiles::new(pull, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn checks(&self, pull: PullNumber) -> ChecksList {
        ChecksList::new(pull, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn diff(&self, pull: PullNumber) -> PullDiff {
        PullDiff::new(pull, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn updating(&self, pull: PullNumber) -> BranchUpdate {
        BranchUpdate::new(pull, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn cancelling(&self, run: RunId) -> RunCancel {
        RunCancel::new(run, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn merging(&self, pull: PullNumber, head: CommitSha) -> PullMerge {
        PullMerge::new(pull, head, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn dispatching(&self, branch: Branch, pull: PullNumber) -> MutantsDispatch {
        MutantsDispatch::new(branch, pull, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn behind(&self, head: CommitSha) -> Compare {
        Compare::Behind { head, repository: self.repository.clone(), directory: self.checkout.inner().clone() }
    }

    pub fn ahead(&self, head: CommitSha) -> Compare {
        Compare::Ahead { head, repository: self.repository.clone(), directory: self.checkout.inner().clone() }
    }

    pub fn checked_out<Viewed: Decode>(&self, branch: Branch) -> CheckedOutPull<Viewed> {
        CheckedOutPull::new(branch, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn editing(&self, pull: PullNumber, body: PullBody) -> BodyEdit {
        BodyEdit::new(pull, body, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn runs(&self, commit: CommitSha) -> RunList {
        RunList::new(commit, self.repository.clone(), self.checkout.inner().clone())
    }

    pub fn earlier(&self, runs: &[Run]) -> Vec<RunAttempt> {
        runs.iter().flat_map(|run| run.earlier(&self.repository, self.checkout.inner())).collect()
    }

    pub fn fetch(&self) -> Fetch {
        Fetch::new(self.checkout.inner().clone())
    }

    pub fn worktrees(&self) -> WorktreeList {
        WorktreeList::new(self.checkout.inner().clone())
    }

    pub fn adding(&self, checkout: &Place) -> WorktreeAdd {
        WorktreeAdd::new(checkout.inner().clone(), self.checkout.inner().clone())
    }

    pub fn removing(&self, checkout: &Place) -> WorktreeRemove {
        WorktreeRemove::Forced { checkout: checkout.inner().clone(), directory: self.checkout.inner().clone() }
    }

    pub fn deleting(&self, checkout: &Checkout) -> BranchDelete {
        checkout.deletion(self.checkout.inner().clone())
    }

    pub fn log(&self, commit: CommitSha) -> Log {
        Log::new(commit, self.checkout.inner().clone())
    }

    pub fn blames(&self, diff: Diff, base: CommitSha) -> Vec<Blame> {
        diff.blames(base, self.checkout.inner()).collect()
    }
}
