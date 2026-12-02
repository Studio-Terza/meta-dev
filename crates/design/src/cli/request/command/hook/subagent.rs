mod boundary;
mod desk;
mod hub;

use std::convert::Infallible;
use std::fmt;
use std::path::PathBuf;

use design_messages::CommitSha;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Files;
use gh_ports::{Found, Head, PullHead, RemoteHead};
use git_ports::{Branch, Changes, Listing, MergeHead, StatusShort, WorktreeList};
use json_ports::JsonFailure;
use machine::{Driven, Ended, Next, Played, State, Step, Tape};
use store_ports::Store;

use super::super::Ground;
use super::release::Checkout;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
pub(crate) use crate::cli::request::UnreadStep;
use crate::cli::request::{BranchName, Cause as Escalation, Target};
pub use boundary::Finishing;
use boundary::{At, Branched, Pushed, Reminder, Report, Said};
use desk::Desk;
use hub::{Checking, Citing};

#[derive(Debug)]
struct Untyped;

#[derive(Debug)]
enum Unsettled {
    Unheld(Option<CommitSha>),
    Merging(PathBuf),
    Dirty(PathBuf, Vec<String>),
    Unpushed(PathBuf, Option<CommitSha>),
}

#[derive(Debug)]
struct Sent<'report> {
    at: &'report At,
    unsettled: Unsettled,
}

#[derive(Debug)]
struct Tip {
    branch: Branch,
    head: Option<CommitSha>,
}

#[derive(Debug)]
struct Settling<'ground, F: Files, S: Store> {
    desk: Desk<'ground, F, S>,
    report: &'ground Report,
    checkout: PathBuf,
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
    head: CommitSha,
}

#[derive(State, Debug)]
#[state(to = Surveyed<'ground, F, S>, by = Surveying::statused)]
struct Surveying<'ground, F: Files, S: Store> {
    #[asks]
    status: StatusShort,
    settling: Settling<'ground, F, S>,
    worktree: Checkout,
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
        let resolved = local.checkout.as_ref().map(|checkout| ground.resolved(checkout.as_ref()));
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
                Ended(Ok(Reply::Block { reason: Untyped.to_string() })).driven(tape)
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

impl Sent<'_> {
    fn ended(at: &At, unsettled: Unsettled) -> Ended<Result<Reply<'static>, Failure>> {
        Ended(Ok(Reply::Block { reason: Sent { at, unsettled }.to_string() }))
    }
}

impl<'ground, F: Files, S: Store> Settling<'ground, F, S> {
    fn began(self) -> Began<'ground, F, S> {
        let directory = self.checkout.clone();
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
                worktrees: WorktreeList { directory: self.checkout.clone() },
                settling: self,
                branch: tip.branch,
                head,
            }),
            None => Step::Ended(Sent::ended(at, Unsettled::Unheld(tip.head))),
        }
    }

    fn landing(self) -> Landing<'ground, F, S> {
        let Settling { desk, report, checkout } = self;
        match report {
            Report::Blocked(at, blocker) => {
                Landing::Ended(desk.escalated(Some(at), Escalation::Blocker(blocker.clone())))
            }
            Report::Done(At::Pull(pushed)) => {
                Landing::Checking(Checking::began(desk, checkout, *pushed, vec![Target::from(pushed)]))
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
                merging: MergeHead { directory: worktree.as_ref().to_path_buf() },
                settling,
                worktree,
                head,
            }),
            Ok(None) => Sought::Landing(settling.landing()),
        }
    }
}

impl<'ground, F: Files, S: Store> Probing<'ground, F, S> {
    fn probed(self, merging: Option<Ran>) -> Step<Surveying<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let Probing { settling, worktree, head, .. } = self;
        match merging.and_then(Ran::printed) {
            Some(_merging) => {
                let shown = settling.desk.ground.rendered(worktree.as_ref()).to_path_buf();
                Step::Ended(Sent::ended(settling.report.at(), Unsettled::Merging(shown)))
            }
            None => Step::Next(Surveying {
                status: StatusShort { directory: worktree.as_ref().to_path_buf() },
                settling,
                worktree,
                head,
            }),
        }
    }
}

impl<'ground, F: Files, S: Store> Surveying<'ground, F, S> {
    fn statused(self, status: Result<Changes, Unanswered<Infallible>>) -> Surveyed<'ground, F, S> {
        let Surveying { settling, worktree, head, .. } = self;
        let shown = settling.desk.ground.rendered(worktree.as_ref()).to_path_buf();
        let at = settling.report.at();
        match status.map(Changes::dirty) {
            Err(_unrun) => Surveyed::Ended(settling.unread(UnreadStep::Status)),
            Ok(Some(dirty)) => Surveyed::Ended(Sent::ended(at, Unsettled::Dirty(shown, dirty))),
            Ok(None) if worktree.head() != Some(head) => {
                Surveyed::Ended(Sent::ended(at, Unsettled::Unpushed(shown, worktree.head())))
            }
            Ok(None) => Surveyed::Landing(settling.landing()),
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

impl fmt::Display for Sent<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Sent { at, unsettled } = self;
        let named = match at {
            At::Pull(pushed) => format!("Pull request #{}", pushed.pull()),
            At::Branch(branched) => format!("Branch {}", branched.branch()),
        };
        let reported = at.head();
        match unsettled {
            Unsettled::Unheld(Some(held)) => {
                write!(formatter, "{named} has head {held} on the remote, not {reported}.")
            }
            Unsettled::Unheld(None) => write!(formatter, "{named} is not on the remote."),
            Unsettled::Merging(worktree) => {
                write!(formatter, "Worktree {} is in an unfinished merge; finish it and commit.", worktree.display())
            }
            Unsettled::Dirty(worktree, _changed) => write!(
                formatter,
                "Worktree {} has uncommitted changes; commit them, or delete what should not be kept.",
                worktree.display()
            ),
            Unsettled::Unpushed(worktree, Some(held)) => {
                write!(formatter, "Worktree {} is at {held}, not {reported}.", worktree.display())
            }
            Unsettled::Unpushed(worktree, None) => {
                write!(formatter, "Worktree {} holds no commit, not {reported}.", worktree.display())
            }
        }?;
        write!(formatter, " Push, then end with the same line naming the full sha of the pushed head.")?;
        match unsettled {
            Unsettled::Dirty(_worktree, changed) => changed.iter().try_for_each(|line| write!(formatter, "\n{line}")),
            Unsettled::Unheld(_) | Unsettled::Merging(_) | Unsettled::Unpushed(..) => Ok(()),
        }
    }
}
