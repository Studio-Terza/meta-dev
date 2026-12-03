mod boundary;
mod desk;
mod hub;

use std::convert::Infallible;
use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::CommitSha;
use gh_ports::{Found, Head, PullHead, RemoteHead};
use git_ports::{Branch, Changes, Listing, MergeHead, StatusShort, WorktreeList};
use json_ports::JsonFailure;
use machine::{Answerer, Driven, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;

use super::super::Ground;
use super::release::Checkout;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
pub(crate) use crate::cli::request::UnreadStep;
use crate::cli::request::{BranchName, Cause as Escalation, Kept, Local, Place, Target};
pub use boundary::Finishing;
use boundary::{At, Branched, Pushed, Reminder, Report, Said};
use desk::{Desk, Finished, Sent, Then, Unsettled};
use hub::{Checking, Citing};

#[derive(Debug)]
struct Untyped;

#[derive(Debug)]
struct Tip {
    branch: Branch,
    head: Option<CommitSha>,
}

#[derive(Debug)]
struct Settling<'ground> {
    desk: Desk<'ground>,
    report: &'ground Report,
    checkout: Place,
}

#[derive(Next, Debug)]
enum Began<'ground> {
    Finished(Finished),
    Heading(Heading<'ground>),
    Remote(Remote<'ground>),
}

#[derive(Next, Debug)]
enum Landing<'ground> {
    Finished(Finished),
    Citing(Citing<'ground>),
    Checking(Checking<'ground>),
}

#[derive(Next, Debug)]
enum Sought<'ground> {
    Finished(Finished),
    Probing(Probing<'ground>),
    Landing(Landing<'ground>),
}

#[derive(Next, Debug)]
enum Surveyed<'ground> {
    Finished(Finished),
    Landing(Landing<'ground>),
}

impl Hook for Finishing {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground<'hook>,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        let directory = ground.resolved(self.directory());
        let desk = Desk { ground, local: Local::default(), directory, agent: self.agent(), start: tape.now() };
        Opening { local: Read(ground.kept(Kept::Local).file()), finishing: self, unread: desk }.driven(tape)
    }
}

impl<'ground> Settling<'ground> {
    fn began(self) -> Began<'ground> {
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

    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(self.report.at()), Escalation::Unread(step), Vec::new())
    }

    fn tipped(self, tip: Tip) -> Then<Seeking<'ground>> {
        let at = self.report.at();
        match tip.head.filter(|held| *held == at.head()) {
            Some(head) => Then::Next(Seeking {
                worktrees: WorktreeList { directory: self.checkout.inner().clone() },
                settling: self,
                branch: tip.branch,
                head,
            }),
            None => Then::finished(Sent::ended(at, Unsettled::Unheld(tip.head))),
        }
    }

    fn landing(self, branch: Branch) -> Landing<'ground> {
        let Settling { desk, report, checkout } = self;
        match report {
            Report::Blocked(at, blocker) => {
                Landing::Finished(desk.escalated(Some(at), Escalation::Blocker(blocker.clone()), Vec::new()))
            }
            Report::Done(At::Pull(pushed)) => {
                Landing::Checking(Checking::began(desk, checkout, branch, *pushed, vec![Target::from(pushed)]))
            }
            Report::Done(At::Branch(branched)) => Landing::Citing(Citing::began(desk, checkout, branched.clone())),
        }
    }
}

#[steps]
impl<'ground> Settling<'ground> {
    #[asks(local: Read)]
    fn opening(finishing: &'ground Finishing, unread: Desk<'ground>, read: Result<Text, Refusal>) -> Began<'ground> {
        let desk = Desk { local: Local::heard(read), ..unread };
        let resolved = desk.local.checkout.as_ref().map(|checkout| desk.ground.resolved(checkout));
        let escalated =
            |opened: &Desk<'_>, at, escalation| Began::Finished(opened.escalated(at, escalation, Vec::new()));
        match (finishing.said(), finishing.reminder(), resolved) {
            (Said::Typed(report), _reminder, Some(checkout)) => Settling { desk, report, checkout }.began(),
            (Said::Typed(Report::Blocked(at, blocker)), _reminder, None) => {
                escalated(&desk, Some(at), Escalation::Blocker(blocker.clone()))
            }
            (Said::Typed(Report::Done(at)), _reminder, None) => {
                escalated(&desk, Some(at), Escalation::Unread(UnreadStep::NoCheckout))
            }
            (Said::Untyped, Reminder::First, _checkout) => {
                Began::Finished(Desk::finished(Ok(Reply::Block { reason: Shown::said(Untyped) }), Vec::new()))
            }
            (Said::Untyped, Reminder::Repeated, _checkout) => {
                escalated(&desk, None, Escalation::Unread(UnreadStep::Ending))
            }
        }
    }

    #[asks(head: PullHead)]
    fn heading(settling: Settling<'ground>, viewed: Result<Head, Unanswered<JsonFailure>>) -> Then<Seeking<'ground>> {
        match viewed {
            Ok(head) => settling.tipped(Tip { branch: head.branch().clone(), head: Some(head.head()) }),
            Err(_unread) => Then::finished(settling.unread(UnreadStep::Head)),
        }
    }

    #[asks(remote: RemoteHead)]
    fn remote(
        remote: RemoteHead,
        settling: Settling<'ground>,
        answered: Result<Found, Unanswered<JsonFailure>>,
    ) -> Then<Seeking<'ground>> {
        match answered {
            Ok(found) => settling.tipped(Tip { branch: remote.branch, head: found.head() }),
            Err(_unread) => Then::finished(settling.unread(UnreadStep::Remote)),
        }
    }

    #[asks(worktrees: WorktreeList)]
    fn seeking(
        settling: Settling<'ground>,
        branch: Branch,
        head: CommitSha,
        answered: Result<Listing, Unanswered<Infallible>>,
    ) -> Sought<'ground> {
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
            Err(_unlisted) => Sought::Finished(settling.unread(UnreadStep::Worktrees)),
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

    #[asks(merging: MergeHead)]
    fn probing(
        settling: Settling<'ground>,
        worktree: Checkout,
        branch: Branch,
        head: CommitSha,
        merging: Option<Ran>,
    ) -> Then<Surveying<'ground>> {
        match merging.and_then(Ran::printed) {
            Some(_merging) => {
                let shown = settling.desk.ground.rendered(worktree.place());
                Then::finished(Sent::ended(settling.report.at(), Unsettled::Merging(shown)))
            }
            None => Then::Next(Surveying {
                status: StatusShort { directory: worktree.place().inner().clone() },
                settling,
                worktree,
                branch,
                head,
            }),
        }
    }

    #[asks(status: StatusShort)]
    fn surveying(
        settling: Settling<'ground>,
        worktree: &Checkout,
        branch: Branch,
        head: CommitSha,
        status: Result<Changes, Unanswered<Infallible>>,
    ) -> Surveyed<'ground> {
        let shown = settling.desk.ground.rendered(worktree.place());
        let at = settling.report.at();
        match status.map(Changes::dirty) {
            Err(_unrun) => Surveyed::Finished(settling.unread(UnreadStep::Status)),
            Ok(Some(dirty)) => Surveyed::Finished(Sent::ended(at, Unsettled::Dirty(shown, dirty))),
            Ok(None) if worktree.head() != Some(head) => {
                Surveyed::Finished(Sent::ended(at, Unsettled::Unpushed(shown, worktree.head())))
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
