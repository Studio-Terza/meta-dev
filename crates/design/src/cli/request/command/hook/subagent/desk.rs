use std::fmt;

use console_ports::Shown;
use design_messages::AgentId;
use gh_ports::CommitSha;
use git_ports::Changes;
use invariants::Ignoring;
use machine::{Commit, Driven, Edge, Ended, Next};
use newtype::Wrapping;
use timer_ports::Wall;

use super::super::super::super::Ground;
use super::super::emit::{Applied, Applying, Emitted};
use super::super::reply::Reply;
use super::boundary::{At, FailedJob};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause as Escalation, Given, Local, Place, Queue, Target, Title};
use crate::{HookEvent, Outcome};

pub(super) type Finished = Applying<Concluding>;

#[derive(Next, Debug)]
pub(super) enum Then<S: Driven<Ended = Result<Reply<'static>, Failure>>> {
    Finished(Finished),
    Next(S),
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Ended<Result<Reply<'static>, Failure>>, by = Concluding::concluded)]
pub(super) struct Concluding {
    reply: Result<Reply<'static>, Failure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Stop,
    MergeMain { lacking: Vec<Title> },
    Failing(Vec<FailedJob>),
    Escalate(Escalation),
}

#[derive(Debug)]
pub(super) struct Desk<'ground> {
    pub ground: &'ground Ground<'ground>,
    pub local: Local,
    pub directory: Place,
    pub agent: Option<&'ground AgentId>,
    pub start: Wall,
}

impl Desk<'_> {
    pub(super) fn escalated(&self, at: Option<&At>, escalation: Escalation, commits: Vec<Commit>) -> Finished {
        let from = self.ground.rendered(&self.directory);
        let patch = Queue::escalation(at.map(Target::from), escalation, &from);
        match self.queue() {
            Some(place) => Emitted::new(Some((place, patch)), commits)
                .applied(Concluding { reply: Ok(Reply::Pass(Outcome::Escalated)) }),
            None => Desk::finished(Err(Failure::Unplaced), commits),
        }
    }

    pub(super) fn cleared(&self, passed: &[Target], commits: Vec<Commit>) -> Finished {
        let queue = self.queue().map(|place| (place, Queue::clearing(passed)));
        Emitted::new(queue, commits)
            .applied(Concluding { reply: Ok(Reply::Pass(Outcome::Hooked(HookEvent::SubagentStop))) })
    }

    pub(super) fn finished(reply: Result<Reply<'static>, Failure>, commits: Vec<Commit>) -> Finished {
        Emitted::new(None, commits).applied(Concluding { reply })
    }

    fn queue(&self) -> Option<Place> {
        self.local.queue.as_ref().map(|file| self.ground.resolved(file))
    }
}

impl Concluding {
    fn concluded(self, applied: Applied) -> Ended<Result<Reply<'static>, Failure>> {
        let Applied { queued, stored } = applied;
        let _stored = stored.ignoring(Ignored::Unremembered);
        Ended(queued.and(self.reply))
    }
}

#[derive(Debug)]
pub(super) enum Unsettled {
    Unheld(Option<CommitSha>),
    Merging(Given),
    Dirty(Given, Changes),
    Unpushed(Given, Option<CommitSha>),
}

#[derive(Debug)]
pub(super) struct Sent<'report> {
    at: &'report At,
    unsettled: Unsettled,
}

impl Sent<'_> {
    pub(super) fn ended(at: &At, unsettled: Unsettled) -> Finished {
        Desk::finished(Ok(Reply::Block { reason: Shown::said(Sent { at, unsettled }) }), Vec::new())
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
                let shown = worktree.inner().display();
                write!(formatter, "Worktree {shown} is in an unfinished merge; finish it and commit.")
            }
            Unsettled::Dirty(worktree, _changed) => write!(
                formatter,
                "Worktree {} has uncommitted changes; commit them, or delete what should not be kept.",
                worktree.inner().display()
            ),
            Unsettled::Unpushed(worktree, Some(held)) => {
                write!(formatter, "Worktree {} is at {held}, not {reported}.", worktree.inner().display())
            }
            Unsettled::Unpushed(worktree, None) => {
                write!(formatter, "Worktree {} holds no commit, not {reported}.", worktree.inner().display())
            }
        }?;
        write!(formatter, " Push, then end with the same line naming the full sha of the pushed head.")?;
        match unsettled {
            Unsettled::Dirty(_worktree, changed) => {
                changed.lines().iter().try_for_each(|line| write!(formatter, "\n{line}"))
            }
            Unsettled::Unheld(_) | Unsettled::Merging(_) | Unsettled::Unpushed(..) => Ok(()),
        }
    }
}
