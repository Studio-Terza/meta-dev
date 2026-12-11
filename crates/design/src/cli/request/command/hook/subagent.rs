mod boundary;
mod desk;
mod hub;

use std::convert::Infallible;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::CommitSha;
use gh_ports::{Found, Head, PullHead, RemoteHead};
use git_ports::{Branch, Changes, Listing, MergeHead, StatusShort, WorktreeList};
use json_ports::JsonFailure;
use machine::{Answerer, Boxed, Driven, Next, Played, Read, Refusal, State, Tape};
use newtype::Wrapping;

use super::super::Ground;
use super::super::reconciling::Locking;
use super::release::Checkout;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
pub(crate) use crate::cli::request::UnreadStep;
use crate::cli::request::{BranchName, Cause as Escalation, Kept, Local, Origin, Target};
pub use boundary::Finishing;
use boundary::{At, Branched, Pushed, Reminder, Report, Said};
use desk::{Desk, Finished, Sent, Then, Unsettled};
use hub::{Awaiting, Citing, Watched};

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
    origin: Origin,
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
    Checking(Boxed<Locking<Awaiting<'ground>>>),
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
        ground: &'hook Ground,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        let directory = self.made(|_said, _reminder, cwd| ground.resolved(cwd));
        let desk = tape.made(|now| Desk { ground, local: Local::default(), directory, start: now });
        Opening { local: Read(ground.kept(Kept::Local).file()), finishing: self, unread: desk }.driven(tape)
    }
}

impl<'ground> Settling<'ground> {
    fn began(self) -> Began<'ground> {
        let Origin { checkout, repository } = self.origin.clone();
        let directory = checkout.inner().clone();
        match self.report.made(|at| at) {
            At::Pull(pushed) => Began::Heading(Heading {
                head: pushed.made(|pull, _head| PullHead { pull, repository, directory }),
                settling: self,
            }),
            At::Branch(branched) => Began::Remote(Remote {
                remote: branched.made(|branch, _head| RemoteHead { branch: branch.clone(), repository, directory }),
                settling: self,
            }),
        }
    }

    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(self.report.made(|at| at)), Escalation::Unread(step))
    }

    fn tipped(self, tip: Tip) -> Then<Seeking<'ground>> {
        let at = self.report.made(|at| at);
        match tip.head.filter(|held| *held == at.head()) {
            Some(head) => Then::Next(Seeking {
                worktrees: WorktreeList { directory: self.origin.checkout.inner().clone() },
                settling: self,
                branch: tip.branch,
                head,
            }),
            None => Then::finished(Sent::ended(at, Unsettled::Unheld(tip.head))),
        }
    }

    fn landing(self) -> Landing<'ground> {
        let Settling { desk, report, origin } = self;
        match report {
            Report::Blocked(at, blocker) => {
                Landing::Finished(desk.escalated(Some(at), Escalation::Blocker(blocker.clone())))
            }
            Report::Done(At::Pull(pushed)) => {
                Landing::Checking(Watched::began(desk, origin, *pushed, vec![Target::from(pushed)]))
            }
            Report::Done(At::Branch(branched)) => Landing::Citing(Citing::began(desk, origin, branched.clone())),
        }
    }
}

#[derive(State, Debug)]
#[state(Next = Began<'ground>, by = Settling::opening)]
struct Opening<'ground> {
    #[asks]
    local: Read,
    finishing: &'ground Finishing,
    unread: Desk<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Then<Seeking<'ground>>, by = Settling::heading)]
struct Heading<'ground> {
    #[asks]
    head: PullHead,
    settling: Settling<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Then<Seeking<'ground>>, by = Settling::remote)]
struct Remote<'ground> {
    #[asks]
    remote: RemoteHead,
    settling: Settling<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Sought<'ground>, by = Settling::seeking)]
struct Seeking<'ground> {
    #[asks]
    worktrees: WorktreeList,
    settling: Settling<'ground>,
    branch: Branch,
    head: CommitSha,
}

#[derive(State, Debug)]
#[state(Next = Then<Surveying<'ground>>, by = Settling::probing)]
struct Probing<'ground> {
    #[asks]
    merging: MergeHead,
    settling: Settling<'ground>,
    worktree: Checkout,
    head: CommitSha,
}

#[derive(State, Debug)]
#[state(Next = Surveyed<'ground>, by = Settling::surveying)]
struct Surveying<'ground> {
    #[asks]
    status: StatusShort,
    settling: Settling<'ground>,
    worktree: Checkout,
    head: CommitSha,
}

impl<'ground> Settling<'ground> {
    fn opening(state: Opening<'ground>, read: Result<Text, Refusal>) -> Began<'ground> {
        let Opening { finishing, unread, .. } = state;
        let desk = Desk { local: Local::heard(read), ..unread };
        let resolved = desk.local.origin(|given| desk.ground.resolved(given));
        let escalated = |opened: &Desk<'_>, at, escalation| Began::Finished(opened.escalated(at, escalation));
        let (said, reminder) = finishing.made(|said, reminder, _directory| (said, reminder));
        match (said, reminder, resolved) {
            (Said::Typed(report), _reminder, Some(origin)) => Settling { desk, report, origin }.began(),
            (Said::Typed(Report::Blocked(at, blocker)), _reminder, None) => {
                escalated(&desk, Some(at), Escalation::Blocker(blocker.clone()))
            }
            (Said::Typed(Report::Done(at)), _reminder, None) => {
                escalated(&desk, Some(at), Escalation::Unread(UnreadStep::NoCheckout))
            }
            (Said::Untyped, Reminder::First, _checkout) => {
                Began::Finished(Desk::finished(Ok(Reply::Block { reason: Shown::said(Untyped::TOLD) })))
            }
            (Said::Untyped, Reminder::Repeated, _checkout) => {
                escalated(&desk, None, Escalation::Unread(UnreadStep::Ending))
            }
        }
    }

    fn heading(state: Heading<'ground>, viewed: Result<Head, Unanswered<JsonFailure>>) -> Then<Seeking<'ground>> {
        let Heading { settling, .. } = state;
        match viewed {
            Ok(head) => settling.tipped(head.made(|branch, sha| Tip { branch: branch.clone(), head: Some(sha) })),
            Err(_unread) => Then::finished(settling.unread(UnreadStep::Head)),
        }
    }

    fn remote(state: Remote<'ground>, answered: Result<Found, Unanswered<JsonFailure>>) -> Then<Seeking<'ground>> {
        let Remote { remote, settling } = state;
        match answered {
            Ok(found) => settling.tipped(Tip { branch: remote.branch, head: found.head() }),
            Err(_unread) => Then::finished(settling.unread(UnreadStep::Remote)),
        }
    }

    fn seeking(state: Seeking<'ground>, answered: Result<Listing, Unanswered<Infallible>>) -> Sought<'ground> {
        let Seeking { settling, branch, head, .. } = state;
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
                merging: MergeHead { directory: worktree.made(|place, _head| place.inner().clone()) },
                settling,
                worktree,
                head,
            }),
            Ok(None) => Sought::Landing(settling.landing()),
        }
    }

    fn probing(state: Probing<'ground>, merging: Option<Ran>) -> Then<Surveying<'ground>> {
        let Probing { settling, worktree, head, .. } = state;
        match merging.and_then(Ran::printed) {
            Some(_merging) => {
                let shown = worktree.made(|place, _head| settling.desk.ground.rendered(place));
                Then::finished(Sent::ended(settling.report.made(|at| at), Unsettled::Merging(shown)))
            }
            None => Then::Next(Surveying {
                status: StatusShort { directory: worktree.made(|place, _head| place.inner().clone()) },
                settling,
                worktree,
                head,
            }),
        }
    }

    fn surveying(state: Surveying<'ground>, status: Result<Changes, Unanswered<Infallible>>) -> Surveyed<'ground> {
        let Surveying { settling, worktree, head, .. } = state;
        let shown = worktree.made(|place, _head| settling.desk.ground.rendered(place));
        let at = settling.report.made(|at| at);
        match status.map(Changes::dirty) {
            Err(_unrun) => Surveyed::Finished(settling.unread(UnreadStep::Status)),
            Ok(Some(dirty)) => Surveyed::Finished(Sent::ended(at, Unsettled::Dirty(shown, dirty))),
            Ok(None) if worktree.at(head).is_none() => {
                let unpushed = worktree.made(|_place, held| Unsettled::Unpushed(shown, held));
                Surveyed::Finished(Sent::ended(at, unpushed))
            }
            Ok(None) => Surveyed::Landing(settling.landing()),
        }
    }
}

impl From<&Pushed> for Target {
    fn from(pushed: &Pushed) -> Target {
        pushed.made(|pull, _head| Target::Pull(pull))
    }
}

impl From<&Branched> for Target {
    fn from(branched: &Branched) -> Target {
        branched.made(|branch, _head| Target::Branch(BranchName::new(branch.to_string())))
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

impl Untyped {
    const TOLD: &'static str = "End your turn with exactly one line and nothing else: DONE <branch> <full sha> once \
         that commit is the pushed head of a branch with no pull request yet, DONE #<pr> <full sha> once the pull \
         request's head is that commit, or BLOCKED #<pr> <full sha> <cause> when you cannot go on. The cause is one \
         of: design <path::to::function> when that function cannot change without a design call, question \
         <project#Dn> when the transcript, once searched, holds no ruling that detail needs, or ci when CI \
         infrastructure fails. Anything else is not a block: go on with the work.";
}
