use console_ports::Shown;
use design_messages::AgentId;
use gh_ports::CommitSha;
use git_ports::Changes;
use invariants::Ignoring;
use machine::{Boxed, Commit, Driven, Edge, Ended, Next};
use timer_ports::Wall;

use super::super::super::super::Ground;
use super::super::emit::{Applied, Applying, Emitted, Patched};
use super::super::reply::Reply;
use super::boundary::{At, FailedJob};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause as Escalation, Encoded, Given, Line, Local, Place, Queue, Sha, Target, Title};
use crate::{HookEvent, Outcome};

#[derive(Next, Debug)]
pub(super) enum Finished {
    Applying(Applying<Concluding>),
}

#[derive(Next, Debug)]
pub(super) enum Then<S: Driven<Ended = Result<Reply<'static>, Failure>>> {
    Finished(Boxed<Finished>),
    Next(S),
}

impl<S: Driven<Ended = Result<Reply<'static>, Failure>>> Then<S> {
    pub(super) fn finished(finished: Finished) -> Then<S> {
        Then::Finished(Boxed::new(finished))
    }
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
            Some(file) => Desk::emitted(Some(Patched { file, patch }), Ok(Reply::Pass(Outcome::Escalated)), commits),
            None => Desk::finished(Err(Failure::Unplaced), commits),
        }
    }

    pub(super) fn cleared(&self, passed: &[Target], commits: Vec<Commit>) -> Finished {
        let queue = self.queue().map(|file| Patched { file, patch: Queue::clearing(passed) });
        Desk::emitted(queue, Ok(Reply::Pass(Outcome::Hooked(HookEvent::SubagentStop))), commits)
    }

    pub(super) fn finished(reply: Result<Reply<'static>, Failure>, commits: Vec<Commit>) -> Finished {
        Desk::emitted(None, reply, commits)
    }

    fn emitted(queue: Option<Patched>, reply: Result<Reply<'static>, Failure>, commits: Vec<Commit>) -> Finished {
        Finished::Applying(Emitted::new(queue, commits).applied(Concluding { reply }))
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

#[derive(newtype::Ours, serde::Serialize, Debug)]
pub(super) struct Sent {
    at: Target,
    reported: Sha,
    unsettled: Unsettling,
}

#[derive(newtype::Ours, serde::Serialize, Debug)]
#[serde(rename_all = "kebab-case")]
enum Unsettling {
    Unheld { held: Option<Sha> },
    Merging { worktree: Given },
    Dirty { worktree: Given, changes: Vec<Line> },
    Unpushed { worktree: Given, held: Option<Sha> },
}

impl Sent {
    const TOLD: &'static str = "The reported head below is not settled: unheld when the remote holds another head \
         or none, merging when the worktree is in an unfinished merge to finish and commit, dirty when it has \
         uncommitted changes to commit or delete, unpushed when the worktree is at another commit or none. Push, \
         then end with the same line naming the full sha of the pushed head.";

    pub(super) fn ended(at: &At, unsettled: Unsettled) -> Finished {
        let sha = |head: &CommitSha| Sha::new(head.to_string());
        let unsettling = match unsettled {
            Unsettled::Unheld(held) => Unsettling::Unheld { held: held.as_ref().map(sha) },
            Unsettled::Merging(worktree) => Unsettling::Merging { worktree },
            Unsettled::Dirty(worktree, changed) => {
                Unsettling::Dirty { worktree, changes: changed.lines().iter().cloned().map(Line::new).collect() }
            }
            Unsettled::Unpushed(worktree, held) => Unsettling::Unpushed { worktree, held: held.as_ref().map(sha) },
        };
        let sent = Sent { at: Target::from(at), reported: sha(&at.head()), unsettled: unsettling };
        Desk::finished(Ok(Reply::Block { reason: Encoded::told(&Shown::said(Sent::TOLD), [&sent]) }), Vec::new())
    }
}
