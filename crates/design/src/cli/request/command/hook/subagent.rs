mod boundary;
mod desk;
mod hub;

use std::convert::Infallible;
use std::fmt;

use console_ports::Shown;
use design_messages::CommitSha;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Files;
use gh_ports::{Found, Head, PullHead, RemoteHead};
use git_ports::{Branch, Changes, Listing, MergeHead, StatusShort, WorktreeList};
use json_ports::JsonFailure;
use machine::{Driven, Ended, Next, Played, State, Step, Tape};
use newtype::Wrapping;
use store_ports::Store;

use super::super::Ground;
use super::release::Checkout;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
pub(crate) use crate::cli::request::UnreadStep;
use crate::cli::request::{BranchName, Cause as Escalation, Place, Target};
pub use boundary::Finishing;
use boundary::{At, Branched, Pushed, Reminder, Report, Said};
use desk::{Desk, Sent, Unsettled};
use hub::{Checking, Citing};

#[derive(Debug)]
struct Untyped;

#[derive(Debug)]
struct Tip {
    branch: Branch,
    head: Option<CommitSha>,
}

#[derive(Debug)]
struct Settling<'ground, F: Files, S: Store> {
    desk: Desk<'ground, F, S>,
    report: &'ground Report,
    checkout: Place,
}

#[derive(Next, Debug)]
enum Landing<'ground, F: Files, S: Store> {
    Citing(Citing<'ground, F, S>),
    Checking(Checking<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Next, Debug)]
enum Sought<'ground, F: Files, S: Store> {
    Probing(Probing<'ground, F, S>),
    Landing(Landing<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Next, Debug)]
enum Surveyed<'ground, F: Files, S: Store> {
    Landing(Landing<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Step<Seeking<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Heading::headed)]
struct Heading<'ground, F: Files, S: Store> {
    #[asks]
    head: PullHead,
    settling: Settling<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Step<Seeking<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Remote::found)]
struct Remote<'ground, F: Files, S: Store> {
    #[asks]
    remote: RemoteHead,
    settling: Settling<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Sought<'ground, F, S>, by = Seeking::found)]
struct Seeking<'ground, F: Files, S: Store> {
    #[asks]
    worktrees: WorktreeList,
    settling: Settling<'ground, F, S>,
    branch: Branch,
    head: CommitSha,
}

#[derive(State, Debug)]
#[state(to = Step<Surveying<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Probing::probed)]
struct Probing<'ground, F: Files, S: Store> {
    #[asks]
    merging: MergeHead,
    settling: Settling<'ground, F, S>,
    worktree: Checkout,
    branch: Branch,
    head: CommitSha,
}

#[derive(State, Debug)]
#[state(to = Surveyed<'ground, F, S>, by = Surveying::statused)]
struct Surveying<'ground, F: Files, S: Store> {
    #[asks]
    status: StatusShort,
    settling: Settling<'ground, F, S>,
    worktree: Checkout,
    branch: Branch,
    head: CommitSha,
}

impl Hook for Finishing {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'_>, Failure>> {
        let local = ground.local();
        let directory = ground.resolved(self.directory());
        let resolved = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        let desk = Desk { ground, local: &local, directory: &directory, agent: self.agent(), start: tape.now() };
        match (self.said(), self.reminder(), resolved) {
            (Said::Typed(report), _reminder, Some(checkout)) => {
                Settling { desk, report, checkout }.began().driven(tape)
            }
            (Said::Typed(Report::Blocked(at, blocker)), _reminder, None) => {
                desk.escalated(Some(at), Escalation::Blocker(blocker.clone())).driven(tape)
            }
            (Said::Typed(Report::Done(at)), _reminder, None) => {
                desk.escalated(Some(at), Escalation::Unread(UnreadStep::NoCheckout)).driven(tape)
            }
            (Said::Untyped, Reminder::First, _checkout) => {
                Ended(Ok(Reply::Block { reason: Shown::said(Untyped) })).driven(tape)
            }
            (Said::Untyped, Reminder::Repeated, _checkout) => {
                desk.escalated(None, Escalation::Unread(UnreadStep::Ending)).driven(tape)
            }
        }
    }
}

#[derive(Next, Debug)]
enum Began<'ground, F: Files, S: Store> {
    Heading(Heading<'ground, F, S>),
    Remote(Remote<'ground, F, S>),
}

impl<'ground, F: Files, S: Store> Settling<'ground, F, S> {
    fn began(self) -> Began<'ground, F, S> {
        let directory = self.checkout.inner().clone();
        match self.report.at() {
            At::Pull(pushed) => {
                Began::Heading(Heading { head: PullHead { pull: pushed.pull(), directory }, settling: self })
            }
            At::Branch(branched) => Began::Remote(Remote {
                remote: RemoteHead { branch: branched.branch().clone(), directory },
                settling: self,
            }),
        }
    }

    fn unread(&self, step: UnreadStep) -> Ended<Result<Reply<'static>, Failure>> {
        self.desk.escalated(Some(self.report.at()), Escalation::Unread(step))
    }

    fn tipped(self, tip: Tip) -> Step<Seeking<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let at = self.report.at();
        match tip.head.filter(|held| *held == at.head()) {
            Some(head) => Step::Next(Seeking {
                worktrees: WorktreeList { directory: self.checkout.inner().clone() },
                settling: self,
                branch: tip.branch,
                head,
            }),
            None => Step::Ended(Sent::ended(at, Unsettled::Unheld(tip.head))),
        }
    }

    fn landing(self, branch: Branch) -> Landing<'ground, F, S> {
        let Settling { desk, report, checkout } = self;
        match report {
            Report::Blocked(at, blocker) => {
                Landing::Ended(desk.escalated(Some(at), Escalation::Blocker(blocker.clone())))
            }
            Report::Done(At::Pull(pushed)) => {
                Landing::Checking(Checking::began(desk, checkout, branch, *pushed, vec![Target::from(pushed)]))
            }
            Report::Done(At::Branch(branched)) => Landing::Citing(Citing::began(desk, checkout, branched.clone())),
        }
    }
}

impl<'ground, F: Files, S: Store> Heading<'ground, F, S> {
    fn headed(
        self,
        viewed: Result<Head, Unanswered<JsonFailure>>,
    ) -> Step<Seeking<'ground, F, S>, Result<Reply<'static>, Failure>> {
        match viewed {
            Ok(head) => self.settling.tipped(Tip { branch: head.branch().clone(), head: Some(head.head()) }),
            Err(_unread) => Step::Ended(self.settling.unread(UnreadStep::Head)),
        }
    }
}

impl<'ground, F: Files, S: Store> Remote<'ground, F, S> {
    fn found(
        self,
        answered: Result<Found, Unanswered<JsonFailure>>,
    ) -> Step<Seeking<'ground, F, S>, Result<Reply<'static>, Failure>> {
        match answered {
            Ok(found) => self.settling.tipped(Tip { branch: self.remote.branch, head: found.head() }),
            Err(_unread) => Step::Ended(self.settling.unread(UnreadStep::Remote)),
        }
    }
}

impl<'ground, F: Files, S: Store> Seeking<'ground, F, S> {
    fn found(self, answered: Result<Listing, Unanswered<Infallible>>) -> Sought<'ground, F, S> {
        let Seeking { settling, branch, head, .. } = self;
        let ground = settling.desk.ground;
        let found = answered.map(|listing| {
            let listed = Listing::worktrees(&listing);
            listed
                .listed()
                .iter()
                .map(|worktree| Checkout::new(worktree, ground))
                .find_map(|worktree| worktree.on(&branch))
        });
        match found {
            Err(_unlisted) => Sought::Ended(settling.unread(UnreadStep::Worktrees)),
            Ok(Some(worktree)) => Sought::Probing(Probing {
                merging: MergeHead { directory: worktree.place().inner().clone() },
                settling,
                worktree,
                branch,
                head,
            }),
            Ok(None) => Sought::Landing(settling.landing(branch)),
        }
    }
}

impl<'ground, F: Files, S: Store> Probing<'ground, F, S> {
    fn probed(self, merging: Option<Ran>) -> Step<Surveying<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let Probing { settling, worktree, branch, head, .. } = self;
        match merging.and_then(Ran::printed) {
            Some(_merging) => {
                let shown = settling.desk.ground.rendered(worktree.place());
                Step::Ended(Sent::ended(settling.report.at(), Unsettled::Merging(shown)))
            }
            None => Step::Next(Surveying {
                status: StatusShort { directory: worktree.place().inner().clone() },
                settling,
                worktree,
                branch,
                head,
            }),
        }
    }
}

impl<'ground, F: Files, S: Store> Surveying<'ground, F, S> {
    fn statused(self, status: Result<Changes, Unanswered<Infallible>>) -> Surveyed<'ground, F, S> {
        let Surveying { settling, worktree, branch, head, .. } = self;
        let shown = settling.desk.ground.rendered(worktree.place());
        let at = settling.report.at();
        match status.map(Changes::dirty) {
            Err(_unrun) => Surveyed::Ended(settling.unread(UnreadStep::Status)),
            Ok(Some(dirty)) => Surveyed::Ended(Sent::ended(at, Unsettled::Dirty(shown, dirty))),
            Ok(None) if worktree.head() != Some(head) => {
                Surveyed::Ended(Sent::ended(at, Unsettled::Unpushed(shown, worktree.head())))
            }
            Ok(None) => Surveyed::Landing(settling.landing(branch)),
        }
    }
}

impl From<&Pushed> for Target {
    fn from(pushed: &Pushed) -> Target {
        Target::Pull(pushed.pull())
    }
}

impl From<&Branched> for Target {
    fn from(branched: &Branched) -> Target {
        Target::Branch(BranchName::new(branched.branch().to_string()))
    }
}

impl From<&At> for Target {
    fn from(at: &At) -> Target {
        match at {
            At::Pull(pushed) => Target::from(pushed),
            At::Branch(branched) => Target::from(branched),
        }
    }
}

impl fmt::Display for Untyped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "End your turn with exactly one line and nothing else: DONE <branch> <full sha> once that commit is the \
             pushed head of a branch with no pull request yet, DONE #<pr> <full sha> once the pull request's head is \
             that commit, or BLOCKED #<pr> <full sha> <cause> when you cannot go on. The cause is one of: design \
             <path::to::function> when that function cannot change without a design call, question <project#Dn> \
             when the transcript, once searched, holds no ruling that detail needs, or ci when CI infrastructure \
             fails. Anything else is not a block: go on with the work.",
        )
    }
}
