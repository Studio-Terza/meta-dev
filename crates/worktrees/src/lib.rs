#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use dispatch_ports::{Ran, Unanswered};
use file_ports::Location;
use git_ports::{BranchDelete, Fetch, Moving, Quiet, QuietDay, Worktree, WorktreeList, WorktreeRemove};
use machine::{Answerer, Driven, State};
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
    type Next = Judging;

    fn next(self, ClearingAsks { fetch: _fetched, listed }: Self::Answer) -> Judging {
        let Clearing { checkout, .. } = self;
        let beside = listed.into_iter().flatten().filter_map(|worktree| worktree.beside(&checkout));
        let worktrees: Vec<Worktree> = beside.collect();
        Judging { days: worktrees.iter().map(|worktree| worktree.day(&checkout)).collect(), worktrees, checkout }
    }
}

impl State for Judging {
    type Next = Deleting;

    fn next(self, days: Self::Answer) -> Deleting {
        let Judging { worktrees, checkout, .. } = self;
        let judged = worktrees.into_iter().zip(days);
        let dead: Vec<Worktree> = judged.filter_map(|(worktree, day)| Deleting::dead(worktree, day)).collect();
        Deleting {
            removals: dead.iter().map(|worktree| worktree.removal(&checkout)).collect(),
            branches: dead.iter().map(|worktree| worktree.deletion(&checkout)).collect(),
            dead,
        }
    }
}

impl State for Deleting {
    type Next = Cleared;

    fn next(self, DeletingAsks { removals, branches: _deleted }: Self::Answer) -> Cleared {
        let removed = self.dead.into_iter().zip(removals);
        let cleared = removed.filter(|(_worktree, ran)| matches!(ran, Some(Ran::Succeeded(_))));
        Cleared(cleared.map(|(worktree, _ran)| worktree).collect())
    }
}

impl Driven for Cleared {
    type Ended = Cleared;

    fn driven(self, _: &impl Answerer) -> Cleared {
        self
    }
}

impl Deleting {
    fn dead(worktree: Worktree, day: Result<Quiet, Unanswered<Moving>>) -> Option<Worktree> {
        match day {
            Ok(Quiet) => Some(worktree),
            Err(_moving) => worktree.gone(),
        }
    }
}

impl fmt::Display for Cleared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let told = self.0.iter().map(|worktree| format!("deleted {worktree}\n"));
        formatter.write_str(&told.collect::<String>())
    }
}
