mod boundary;
mod follow;
mod landing;

use std::convert::Infallible;
use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::{Landed, PullLanded, PullNumber, PullState};
use git_ports::{BranchDelete, Changes, Listing, StatusShort, WorktreeList, WorktreeRemove};
use json_ports::JsonFailure;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;

use super::super::Ground;
use super::super::reconciling::Observing;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Given, Held, Kept, Local, Place, Typed, Unread};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::{Checkout, Used};
use follow::{Pushes, Pushing, Respelled};
use landing::{Holding, Landing, Locking, Released, Releasing, Settled};

#[derive(Edge, Debug)]
#[edge(on = Respelled, to = Started<'ground>, by = Merging::merged)]
struct Merging<'ground> {
    cwd: &'ground Given,
    pushed: Vec<Place>,
    ground: &'ground Ground<'ground>,
    merged: Option<Merged>,
}

#[derive(Debug)]
struct Merged {
    pull: PullNumber,
    local: Local,
}

#[derive(Next, Debug)]
enum Started<'ground> {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Viewing(Viewing<'ground>),
    Locking(Locking<'ground>),
}

#[derive(Next, Debug)]
enum Viewed<'ground> {
    Locating(Locating<'ground>),
    Locking(Locking<'ground>),
}

#[derive(Next, Debug)]
enum Located<'ground> {
    Inspecting(Boxed<Inspecting<'ground>>),
    Following(Boxed<Observing<Settled<'ground>>>),
}

#[derive(Next, Debug)]
enum Inspected<'ground> {
    Removing(Boxed<Removing<'ground>>),
    Following(Boxed<Observing<Settled<'ground>>>),
}

#[derive(Next, Debug)]
enum Removed<'ground> {
    Deleting(Deleting<'ground>),
    Following(Boxed<Observing<Settled<'ground>>>),
}

#[derive(Debug)]
struct Misread {
    typed: Typed,
    path: Given,
    read: Unread,
}

impl Hook for Used {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground<'hook>,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        let local = Read(ground.kept(Kept::Local).file());
        match self.tool() {
            Tool::Bash(input) => {
                let pushed = input.pushed(ground, &ground.resolved(self.directory()));
                let merging = Merging { cwd: self.directory(), pushed, ground, merged: None };
                match input.merged(ground) {
                    Some(pull) => Opening { local, merging, pull }.driven(tape),
                    None => merging.pushes().driven(tape),
                }
            }
            Tool::Edit(edited) | Tool::MultiEdit(edited) | Tool::Write(edited) => {
                let path = edited.file().clone();
                let other = Some(ground.resolved(&path)).filter(|file| *file != ground.kept(Kept::Local));
                Rereading { local, edited: other.map(|file| Read(file.file())), ground, path }.driven(tape)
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
        let Some(Merged { pull, local }) = merged else { return Started::Ended(Ended(Ok(Reply::Pass(pushed)))) };
        let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        let repository = checkout.clone().unwrap_or_else(|| directory.clone());
        let releasing = Releasing { ground, repository, directory, pull, local };
        match checkout {
            Some(main) => {
                Started::Viewing(Viewing { landed: PullLanded { pull, directory: main.into_inner() }, releasing })
            }
            None => Started::Locking(releasing.locking(Landing::Unviewed(Holding::from(Held::NoCheckout)))),
        }
    }
}

impl<'ground> Releasing<'ground> {
    fn held(self, held: Held, worktree: &Place) -> Observing<Settled<'ground>> {
        let rendered = self.ground.rendered(worktree);
        self.following(Err(Holding::kept(held, rendered)))
    }
}

#[steps]
impl<'ground> Merging<'ground> {
    #[asks(local: Read, edited: Option<Read>)]
    fn rereading(
        ground: &'ground Ground<'ground>,
        path: &Given,
        local: Result<Text, Refusal>,
        edited: Option<Result<Text, Refusal>>,
    ) -> Ended<Result<Reply<'static>, Failure>> {
        let reread = edited.unwrap_or_else(|| local.clone());
        Ended(Ok(match ground.typed(path, &Local::heard(local)).map(|typed| (typed, typed.reread(reread))) {
            Some((typed, Err(read))) => {
                let misread = Misread { typed, path: ground.rendered(&ground.resolved(path)), read };
                Reply::Block { reason: Shown::said(misread) }
            }
            Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
    }

    #[asks(local: Read)]
    fn opening(merging: Merging<'ground>, pull: PullNumber, read: Result<Text, Refusal>) -> Pushing<Merging<'ground>> {
        Merging { merged: Some(Merged { pull, local: Local::heard(read) }), ..merging }.pushes()
    }

    #[asks(landed: PullLanded)]
    fn viewing(releasing: Releasing<'ground>, viewed: Result<Landed, Unanswered<JsonFailure>>) -> Viewed<'ground> {
        match viewed {
            Ok(landed) => match landed.state() {
                PullState::Merged => {
                    let worktrees = WorktreeList { directory: releasing.repository.inner().clone() };
                    Viewed::Locating(Locating { worktrees, releasing, landed })
                }
                PullState::Open | PullState::Closed => Viewed::Locking(releasing.locking(Landing::Unmerged)),
            },
            Err(_unviewed) => Viewed::Locking(releasing.locking(Landing::Unviewed(Holding::from(Held::Unviewed)))),
        }
    }

    #[asks(worktrees: WorktreeList)]
    fn locating(
        releasing: Releasing<'ground>,
        landed: Landed,
        answered: Result<Listing, Unanswered<Infallible>>,
    ) -> Located<'ground> {
        let ground = releasing.ground;
        let found = answered.map(|listing| {
            let listed = Listing::worktrees(&listing);
            Checkout::found(&landed, listed.listed().iter().map(|worktree| Checkout::new(worktree, ground)))
        });
        match found {
            Ok(Some(checkout)) => {
                let status = StatusShort { directory: checkout.place().inner().clone() };
                Located::Inspecting(Boxed::new(Inspecting { status, releasing, landed, checkout }))
            }
            Ok(None) => Located::Following(Boxed::new(releasing.following(Ok(Released::Untouched)))),
            Err(_unlisted) => Located::Following(Boxed::new(releasing.following(Err(Holding::from(Held::Unlisted))))),
        }
    }

    #[asks(status: StatusShort)]
    fn inspecting(
        releasing: Releasing<'ground>,
        landed: Landed,
        checkout: &Checkout,
        status: Result<Changes, Unanswered<Infallible>>,
    ) -> Inspected<'ground> {
        let worktree = checkout.place().clone();
        let kept = match status.map(Changes::dirty) {
            Err(_unrun) => Some(Held::Unstatused),
            Ok(Some(_changed)) => Some(Held::Dirty),
            Ok(None) => checkout.pushed(&landed).map_or(Some(Held::Unpushed), |_pushed| None),
        };
        if let Some(held) = kept {
            Inspected::Following(Boxed::new(releasing.held(held, &worktree)))
        } else {
            let removal = WorktreeRemove::Here { directory: worktree.inner().clone() };
            Inspected::Removing(Boxed::new(Removing { removal, releasing, landed, worktree }))
        }
    }

    #[asks(removal: WorktreeRemove)]
    fn removing(
        releasing: Releasing<'ground>,
        landed: &Landed,
        worktree: &Place,
        removed: Option<Ran>,
    ) -> Removed<'ground> {
        match removed.and_then(Ran::printed) {
            Some(_printed) => {
                let deletion =
                    BranchDelete { branch: landed.branch().clone(), directory: releasing.repository.inner().clone() };
                Removed::Deleting(Deleting { deletion, releasing })
            }
            None => Removed::Following(Boxed::new(releasing.held(Held::Unremoved, worktree))),
        }
    }

    #[asks(deletion: BranchDelete)]
    fn deleting(releasing: Releasing<'ground>, _deleted: Option<Ran>) -> Observing<Settled<'ground>> {
        releasing.following(Ok(Released::Removed))
    }
}
