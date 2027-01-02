#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;
use std::future::{Ready, ready};

use dispatch_ports::{Printed, Ran};
use file_ports::Location;
use git_ports::{BranchDelete, Fetch, QuietDay, Worktree, WorktreeList, WorktreeRemove};
use machine::{Refusal, State};
use machine_derive::Asking;

#[derive(Asking, Debug)]
pub struct Clearing {
    #[asks]
    fetch: Fetch,
    #[asks]
    listed: WorktreeList,
    checkout: Location,
}

#[derive(Asking, Debug)]
pub struct Judging {
    #[asks]
    days: Vec<QuietDay>,
    worktrees: Vec<Worktree>,
    checkout: Location,
}

#[derive(Asking, Debug)]
pub struct Deleting {
    #[asks]
    removals: Vec<WorktreeRemove>,
    #[asks]
    branches: Vec<BranchDelete>,
    dead: Vec<Worktree>,
}

#[derive(Debug)]
pub struct Cleared(Vec<Worktree>);

impl Clearing {
    #[must_use]
    pub fn new(checkout: Location) -> Clearing {
        Clearing { fetch: Fetch::new(checkout.clone()), listed: WorktreeList::new(checkout.clone()), checkout }
    }
}

impl State for Clearing {
    type Failure = Refusal;
    type Next = Judging;

    fn next(self, ClearingAsks { fetch: _fetched, listed }: Self::Answer) -> Result<Judging, Refusal> {
        let Clearing { checkout, .. } = self;
        let worktrees: Vec<Worktree> = listed.into_iter().filter_map(|worktree| worktree.beside(&checkout)).collect();
        Ok(Judging { days: worktrees.iter().map(|worktree| worktree.day(&checkout)).collect(), worktrees, checkout })
    }
}

impl State for Judging {
    type Failure = Refusal;
    type Next = Deleting;

    fn next(self, days: Self::Answer) -> Result<Deleting, Refusal> {
        let Judging { worktrees, checkout, .. } = self;
        let judged = worktrees.into_iter().zip(days);
        let dead: Vec<Worktree> = judged.filter_map(|(worktree, day)| Deleting::dead(worktree, &day)).collect();
        Ok(Deleting {
            removals: dead.iter().map(|worktree| worktree.removal(&checkout)).collect(),
            branches: dead.iter().map(|worktree| worktree.deletion(&checkout)).collect(),
            dead,
        })
    }
}

impl State for Deleting {
    type Failure = Refusal;
    type Next = Ready<Cleared>;

    fn next(self, DeletingAsks { removals, branches: _deleted }: Self::Answer) -> Result<Ready<Cleared>, Refusal> {
        let removed = self.dead.into_iter().zip(removals);
        let cleared = removed.filter(|(_worktree, ran)| matches!(ran, Ran::Succeeded(_)));
        Ok(ready(Cleared(cleared.map(|(worktree, _ran)| worktree).collect())))
    }
}

impl Deleting {
    fn dead(worktree: Worktree, day: &Ran) -> Option<Worktree> {
        if *day == Ran::Succeeded(Printed::default()) { Some(worktree) } else { worktree.gone() }
    }
}

impl fmt::Display for Cleared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let told = self.0.iter().map(|worktree| format!("deleted {worktree}\n"));
        formatter.write_str(&told.collect::<String>())
    }
}
