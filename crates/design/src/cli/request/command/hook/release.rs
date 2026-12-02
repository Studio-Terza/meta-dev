mod boundary;
mod follow;
mod install;
mod landing;

use std::convert::Infallible;
use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Files;
use gh_ports::{Landed, PullLanded, PullState};
use git_ports::{BranchDelete, Changes, Listing, StatusShort, WorktreeList, WorktreeRemove};
use json_ports::JsonFailure;
use machine::{Driven, Edge, Ended, Next, Played, State, Tape};
use newtype::Wrapping;
use store_ports::Store;

use super::super::Ground;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Given, Held, Place, Typed, Unread};
use crate::{HookEvent, Outcome};
pub use boundary::{Checkout, Used};
use boundary::{Input, Tool};
use follow::{Pushes, Respelled};
use install::{Begun, Installing};
use landing::{Holding, Landing, Released, Releasing};

#[derive(Edge, Debug)]
#[edge(on = Respelled, to = Started<'ground, F, S>, by = Merging::merged)]
struct Merging<'ground, F: Files, S: Store> {
    input: &'ground Input,
    cwd: &'ground Given,
    ground: &'ground Ground<'ground, F, S>,
}

#[derive(Next, Debug)]
enum Started<'ground, F: Files, S: Store> {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Viewing(Viewing<'ground, F, S>),
}

#[derive(Next, Debug)]
enum Viewed<'ground, F: Files, S: Store> {
    Locating(Locating<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Next, Debug)]
enum Located<'ground, F: Files, S: Store> {
    Inspecting(Inspecting<'ground, F, S>),
    Installing(Begun<'ground, F, S>),
}

#[derive(Next, Debug)]
enum Inspected<'ground, F: Files, S: Store> {
    Removing(Removing<'ground, F, S>),
    Installing(Begun<'ground, F, S>),
}

#[derive(Next, Debug)]
enum Removed<'ground, F: Files, S: Store> {
    Deleting(Deleting<'ground, F, S>),
    Installing(Begun<'ground, F, S>),
}

#[derive(State, Debug)]
#[state(to = Viewed<'ground, F, S>, by = Viewing::viewed)]
struct Viewing<'ground, F: Files, S: Store> {
    #[asks]
    landed: PullLanded,
    releasing: Releasing<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Located<'ground, F, S>, by = Locating::located)]
struct Locating<'ground, F: Files, S: Store> {
    #[asks]
    worktrees: WorktreeList,
    releasing: Releasing<'ground, F, S>,
    landed: Landed,
}

#[derive(State, Debug)]
#[state(to = Inspected<'ground, F, S>, by = Inspecting::inspected)]
struct Inspecting<'ground, F: Files, S: Store> {
    #[asks]
    status: StatusShort,
    releasing: Releasing<'ground, F, S>,
    landed: Landed,
    checkout: Checkout,
}

#[derive(State, Debug)]
#[state(to = Removed<'ground, F, S>, by = Removing::removed)]
struct Removing<'ground, F: Files, S: Store> {
    #[asks]
    removal: WorktreeRemove,
    releasing: Releasing<'ground, F, S>,
    landed: Landed,
    worktree: Place,
}

#[derive(State, Debug)]
#[state(to = Begun<'ground, F, S>, by = Deleting::deleted)]
struct Deleting<'ground, F: Files, S: Store> {
    #[asks]
    deletion: BranchDelete,
    releasing: Releasing<'ground, F, S>,
}

#[derive(Debug)]
struct Misread {
    typed: Typed,
    path: Given,
    read: Unread,
}

impl Hook for Used {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'_>, Failure>> {
        match self.tool() {
            Tool::Bash(input) => {
                let pushed = input.pushed(ground, &ground.resolved(self.directory()));
                Pushes::begun(pushed, Merging { input, cwd: self.directory(), ground }).driven(tape)
            }
            Tool::Edit(edited) | Tool::MultiEdit(edited) | Tool::Write(edited) => {
                let path = edited.file();
                let reread = ground.written(path).map(|typed| (typed, ground.reread(path, typed)));
                Ended(Ok(match reread {
                    Some((typed, Err(read))) => {
                        let misread = Misread { typed, path: ground.rendered(&ground.resolved(path)), read };
                        Reply::Block { reason: Shown::said(misread) }
                    }
                    Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
                }))
                .driven(tape)
            }
        }
    }
}

impl fmt::Display for Misread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Misread { typed, path, read } = self;
        write!(
            formatter,
            "{} does not read as {typed}, so the hooks that read it will fail: {read}\nFix {} until it reads.",
            path.inner().display(),
            path.inner().display()
        )
    }
}

impl<'ground, F: Files, S: Store> Merging<'ground, F, S> {
    fn merged(self, respelled: Respelled) -> Started<'ground, F, S> {
        let Merging { input, cwd, ground } = self;
        let Respelled(pulls) = respelled;
        let pushed = pulls.first().map_or(Outcome::Hooked(HookEvent::PostToolUse), |_pull| Outcome::Respelled);
        let local = ground.local();
        let directory = ground.resolved(cwd);
        let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        match (input.merged(ground), checkout) {
            (None, _checkout) => Started::Ended(Ended(Ok(Reply::Pass(pushed)))),
            (Some(pull), Some(repository)) => {
                let landed = PullLanded { pull, directory: repository.inner().clone() };
                Started::Viewing(Viewing { landed, releasing: Releasing { ground, repository, directory, pull } })
            }
            (Some(pull), None) => {
                let landing = Landing::Unviewed(Holding::from(Held::NoCheckout));
                Started::Ended(Ended(Ok(Releasing::finished(ground, &directory, pull, &landing, &[]))))
            }
        }
    }
}

impl<'ground, F: Files, S: Store> Releasing<'ground, F, S> {
    fn installing(self, released: Result<Released, Holding>) -> Begun<'ground, F, S> {
        Installing::begun(self, released)
    }

    fn held(self, held: Held, worktree: &Place) -> Begun<'ground, F, S> {
        let rendered = self.ground.rendered(worktree);
        self.installing(Err(Holding::kept(held, rendered)))
    }
}

impl<'ground, F: Files, S: Store> Viewing<'ground, F, S> {
    fn viewed(self, viewed: Result<Landed, Unanswered<JsonFailure>>) -> Viewed<'ground, F, S> {
        let releasing = self.releasing;
        match viewed {
            Ok(landed) => match landed.state() {
                PullState::Merged => Viewed::Locating(Locating {
                    worktrees: WorktreeList { directory: releasing.repository.inner().clone() },
                    releasing,
                    landed,
                }),
                PullState::Open | PullState::Closed => Viewed::Ended(releasing.ended(&Landing::Unmerged)),
            },
            Err(_unviewed) => Viewed::Ended(releasing.ended(&Landing::Unviewed(Holding::from(Held::Unviewed)))),
        }
    }
}

impl<'ground, F: Files, S: Store> Locating<'ground, F, S> {
    fn located(self, answered: Result<Listing, Unanswered<Infallible>>) -> Located<'ground, F, S> {
        let Locating { releasing, landed, .. } = self;
        let ground = releasing.ground;
        let found = answered.map(|listing| {
            let listed = Listing::worktrees(&listing);
            Checkout::found(&landed, listed.listed().iter().map(|worktree| Checkout::new(worktree, ground)))
        });
        match found {
            Ok(Some(checkout)) => Located::Inspecting(Inspecting {
                status: StatusShort { directory: checkout.place().inner().clone() },
                releasing,
                landed,
                checkout,
            }),
            Ok(None) => Located::Installing(releasing.installing(Ok(Released::Untouched))),
            Err(_unlisted) => Located::Installing(releasing.installing(Err(Holding::from(Held::Unlisted)))),
        }
    }
}

impl<'ground, F: Files, S: Store> Inspecting<'ground, F, S> {
    fn inspected(self, status: Result<Changes, Unanswered<Infallible>>) -> Inspected<'ground, F, S> {
        let Inspecting { releasing, landed, checkout, .. } = self;
        let worktree = checkout.place().clone();
        let kept = match status.map(Changes::dirty) {
            Err(_unrun) => Some(Held::Unstatused),
            Ok(Some(_changed)) => Some(Held::Dirty),
            Ok(None) => checkout.pushed(&landed).map_or(Some(Held::Unpushed), |_pushed| None),
        };
        match kept {
            Some(held) => Inspected::Installing(releasing.held(held, &worktree)),
            None => Inspected::Removing(Removing {
                removal: WorktreeRemove::Here { directory: worktree.inner().clone() },
                releasing,
                landed,
                worktree,
            }),
        }
    }
}

impl<'ground, F: Files, S: Store> Removing<'ground, F, S> {
    fn removed(self, removed: Option<Ran>) -> Removed<'ground, F, S> {
        let Removing { releasing, landed, worktree, .. } = self;
        match removed.and_then(Ran::printed) {
            Some(_printed) => Removed::Deleting(Deleting {
                deletion: BranchDelete {
                    branch: landed.branch().clone(),
                    directory: releasing.repository.inner().clone(),
                },
                releasing,
            }),
            None => Removed::Installing(releasing.held(Held::Unremoved, &worktree)),
        }
    }
}

impl<'ground, F: Files, S: Store> Deleting<'ground, F, S> {
    fn deleted(self, _deleted: Option<Ran>) -> Begun<'ground, F, S> {
        self.releasing.installing(Ok(Released::Removed))
    }
}
