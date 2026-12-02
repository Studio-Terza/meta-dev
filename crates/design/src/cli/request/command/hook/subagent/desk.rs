use std::fmt;

use console_ports::Shown;
use design_messages::AgentId;
use file_ports::Files;
use gh_ports::CommitSha;
use git_ports::Changes;
use machine::Ended;
use newtype::Wrapping;
use store_ports::Store;
use timer_ports::Wall;

use super::super::super::super::Ground;
use super::super::reply::Reply;
use super::boundary::{At, FailedJob};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::{Cause as Escalation, Given, Local, Place, Target, Title};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Stop,
    MergeMain { lacking: Vec<Title> },
    Failing(Vec<FailedJob>),
    Escalate(Escalation),
}

#[derive(Debug)]
pub(super) struct Desk<'ground, F: Files, S: Store> {
    pub ground: &'ground Ground<'ground, F, S>,
    pub local: &'ground Local,
    pub directory: &'ground Place,
    pub agent: Option<&'ground AgentId>,
    pub start: Wall,
}

impl<F: Files, S: Store> Desk<'_, F, S> {
    pub(super) fn escalated(&self, at: Option<&At>, escalation: Escalation) -> Ended<Result<Reply<'static>, Failure>> {
        let queued = self.local.queue.as_ref().ok_or(Failure::Unplaced).and_then(|file| {
            let from = self.ground.rendered(self.directory);
            let queue = self.ground.queue(file)?.escalated(at.map(Target::from), escalation, &from);
            self.ground.queued(file, &queue)
        });
        Ended(queued.map(|_written| Reply::Pass(Outcome::Escalated)))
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
    pub(super) fn ended(at: &At, unsettled: Unsettled) -> Ended<Result<Reply<'static>, Failure>> {
        Ended(Ok(Reply::Block { reason: Shown::said(Sent { at, unsettled }) }))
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
