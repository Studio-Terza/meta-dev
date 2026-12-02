mod boundary;
mod follow;
mod install;
mod landing;

use std::convert::Infallible;
use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::{Landed, PullLanded, PullNumber, PullState};
use git_ports::{BranchDelete, Changes, Listing, StatusShort, WorktreeList, WorktreeRemove};
use json_ports::JsonFailure;
use machine::{Driven, Edge, Ended, Next, Played, Read, Refusal, State, Tape};
use newtype::Wrapping;

use super::super::Ground;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Given, Held, Kept, Local, Place, Queue, Typed, Unread};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::{Checkout, Used};
use follow::{Pushes, Pushing, Respelled};
use install::{Begun, Installing};
use landing::{Holding, Landing, Released, Releasing, Settling};

#[derive(State, Debug)]
#[state(to = Queueing<'ground>, by = Opening::opened)]
struct Opening<'ground> {
    #[asks]
    local: Read,
    merging: Merging<'ground>,
    pull: PullNumber,
}

#[derive(State, Debug)]
#[state(to = Pushing<Merging<'ground>>, by = Queueing::queued)]
struct Queueing<'ground> {
    #[asks]
    queue: Option<Read>,
    merging: Merging<'ground>,
    pull: PullNumber,
    local: Local,
}

#[derive(Edge, Debug)]
#[edge(on = Respelled, to = Started<'ground>, by = Merging::merged)]
struct Merging<'ground> {
    cwd: &'ground Given,
    pushed: Vec<Place>,
    ground: &'ground Ground<'ground>,
    merged: Option<(PullNumber, Local, Result<Queue, Failure>)>,
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Reply<'static>, Failure>>, by = Rereading::reread)]
struct Rereading<'ground> {
    #[asks]
    asks: (Read, Read),
    ground: &'ground Ground<'ground>,
    path: Given,
}

#[derive(Next, Debug)]
enum Started<'ground> {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Viewing(Viewing<'ground>),
    Settling(Settling<'ground>),
}

#[derive(Next, Debug)]
enum Viewed<'ground> {
    Locating(Locating<'ground>),
    Settling(Settling<'ground>),
}

#[derive(Next, Debug)]
enum Located<'ground> {
    Inspecting(Inspecting<'ground>),
    Installing(Begun<'ground>),
}

#[derive(Next, Debug)]
enum Inspected<'ground> {
    Removing(Removing<'ground>),
    Installing(Begun<'ground>),
}

#[derive(Next, Debug)]
enum Removed<'ground> {
    Deleting(Deleting<'ground>),
    Installing(Begun<'ground>),
}

#[derive(State, Debug)]
#[state(to = Viewed<'ground>, by = Viewing::viewed)]
struct Viewing<'ground> {
    #[asks]
    landed: PullLanded,
    releasing: Releasing<'ground>,
}

#[derive(State, Debug)]
#[state(to = Located<'ground>, by = Locating::located)]
struct Locating<'ground> {
    #[asks]
    worktrees: WorktreeList,
    releasing: Releasing<'ground>,
    landed: Landed,
}

#[derive(State, Debug)]
#[state(to = Inspected<'ground>, by = Inspecting::inspected)]
struct Inspecting<'ground> {
    #[asks]
    status: StatusShort,
    releasing: Releasing<'ground>,
    landed: Landed,
    checkout: Checkout,
}

#[derive(State, Debug)]
#[state(to = Removed<'ground>, by = Removing::removed)]
struct Removing<'ground> {
    #[asks]
    removal: WorktreeRemove,
    releasing: Releasing<'ground>,
    landed: Landed,
    worktree: Place,
}

#[derive(State, Debug)]
#[state(to = Begun<'ground>, by = Deleting::deleted)]
struct Deleting<'ground> {
    #[asks]
    deletion: BranchDelete,
    releasing: Releasing<'ground>,
}

#[derive(Debug)]
struct Misread {
    typed: Typed,
    path: Given,
    read: Unread,
}

impl Hook for Used {
    fn answered<'hook>(
        &'hook self,
        ground: &'hook Ground<'hook>,
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        match self.tool() {
            Tool::Bash(input) => {
                let pushed = input.pushed(ground, &ground.resolved(self.directory()));
                let merging = Merging { cwd: self.directory(), pushed, ground, merged: None };
                match input.merged(ground) {
                    Some(pull) => Opening { local: Read(ground.kept(Kept::Local).file()), merging, pull }.driven(tape),
                    None => merging.pushes().driven(tape),
                }
            }
            Tool::Edit(edited) | Tool::MultiEdit(edited) | Tool::Write(edited) => {
                let path = edited.file().clone();
                let asks = (Read(ground.kept(Kept::Local).file()), Read(ground.resolved(&path).file()));
                Rereading { asks, ground, path }.driven(tape)
            }
        }
    }
}

impl Rereading<'_> {
    fn reread(
        self,
        (local, read): (Result<Text, Refusal>, Result<Text, Refusal>),
    ) -> Ended<Result<Reply<'static>, Failure>> {
        let Rereading { ground, path, .. } = self;
        Ended(Ok(match ground.typed(&path, &Local::heard(local)).map(|typed| (typed, typed.reread(read))) {
            Some((typed, Err(read))) => {
                let misread = Misread { typed, path: ground.rendered(&ground.resolved(&path)), read };
                Reply::Block { reason: Shown::said(misread) }
            }
            Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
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

impl<'ground> Opening<'ground> {
    fn opened(self, read: Result<Text, Refusal>) -> Queueing<'ground> {
        let Opening { merging, pull, .. } = self;
        let local = Local::heard(read);
        let queue = local.queue.as_ref().map(|file| Read(merging.ground.resolved(file).file()));
        Queueing { queue, merging, pull, local }
    }
}

impl<'ground> Queueing<'ground> {
    fn queued(self, read: Option<Result<Text, Refusal>>) -> Pushing<Merging<'ground>> {
        let Queueing { merging, pull, local, .. } = self;
        let queue = read.map_or(Ok(Queue::default()), Queue::heard);
        Merging { merged: Some((pull, local, queue)), ..merging }.pushes()
    }
}

impl<'ground> Merging<'ground> {
    fn pushes(self) -> Pushing<Merging<'ground>> {
        let pushed = self.pushed.clone();
        Pushes::begun(pushed, self)
    }

    fn merged(self, respelled: Respelled) -> Started<'ground> {
        let Merging { cwd, ground, merged, .. } = self;
        let Respelled(pulls) = respelled;
        let pushed = pulls.first().map_or(Outcome::Hooked(HookEvent::PostToolUse), |_pull| Outcome::Respelled);
        let directory = ground.resolved(cwd);
        match merged {
            None => Started::Ended(Ended(Ok(Reply::Pass(pushed)))),
            Some((pull, local, queue)) => {
                let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
                let repository = checkout.clone().unwrap_or_else(|| directory.clone());
                let releasing = Releasing { ground, repository, directory, pull, local, queue };
                match checkout {
                    Some(repository) => {
                        let landed = PullLanded { pull, directory: repository.into_inner() };
                        Started::Viewing(Viewing { landed, releasing })
                    }
                    None => Started::Settling(
                        releasing.settling(Landing::Unviewed(Holding::from(Held::NoCheckout)), Vec::new()),
                    ),
                }
            }
        }
    }
}

impl<'ground> Releasing<'ground> {
    fn installing(self, released: Result<Released, Holding>) -> Begun<'ground> {
        Installing::begun(self, released)
    }

    fn held(self, held: Held, worktree: &Place) -> Begun<'ground> {
        let rendered = self.ground.rendered(worktree);
        self.installing(Err(Holding::kept(held, rendered)))
    }
}

impl<'ground> Viewing<'ground> {
    fn viewed(self, viewed: Result<Landed, Unanswered<JsonFailure>>) -> Viewed<'ground> {
        let releasing = self.releasing;
        match viewed {
            Ok(landed) => match landed.state() {
                PullState::Merged => Viewed::Locating(Locating {
                    worktrees: WorktreeList { directory: releasing.repository.inner().clone() },
                    releasing,
                    landed,
                }),
                PullState::Open | PullState::Closed => {
                    Viewed::Settling(releasing.settling(Landing::Unmerged, Vec::new()))
                }
            },
            Err(_unviewed) => {
                Viewed::Settling(releasing.settling(Landing::Unviewed(Holding::from(Held::Unviewed)), Vec::new()))
            }
        }
    }
}

impl<'ground> Locating<'ground> {
    fn located(self, answered: Result<Listing, Unanswered<Infallible>>) -> Located<'ground> {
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

impl<'ground> Inspecting<'ground> {
    fn inspected(self, status: Result<Changes, Unanswered<Infallible>>) -> Inspected<'ground> {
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

impl<'ground> Removing<'ground> {
    fn removed(self, removed: Option<Ran>) -> Removed<'ground> {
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

impl<'ground> Deleting<'ground> {
    fn deleted(self, _deleted: Option<Ran>) -> Begun<'ground> {
        self.releasing.installing(Ok(Released::Removed))
    }
}
