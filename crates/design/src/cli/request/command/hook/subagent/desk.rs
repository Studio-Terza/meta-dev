use std::path::Path;

use design_messages::AgentId;
use file_ports::Files;
use machine::Ended;
use store_ports::Store;
use timer_ports::Wall;

use super::super::super::super::Ground;
use super::super::reply::Reply;
use super::boundary::{At, FailedJob};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::{Cause as Escalation, Local, Target};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Stop,
    MergeMain { lacking: Vec<String> },
    Failing(Vec<FailedJob>),
    Escalate(Escalation),
}

#[derive(Debug)]
pub(super) struct Desk<'ground, F: Files, S: Store> {
    pub ground: &'ground Ground<'ground, F, S>,
    pub local: &'ground Local,
    pub directory: &'ground Path,
    pub agent: Option<&'ground AgentId>,
    pub start: Wall,
}

impl<F: Files, S: Store> Desk<'_, F, S> {
    pub(super) fn escalated(&self, at: Option<&At>, escalation: Escalation) -> Ended<Result<Reply<'static>, Failure>> {
        let queued = self.local.queue.as_ref().ok_or(Failure::Unplaced).and_then(|file| {
            let from = self.ground.rendered(self.directory);
            let queue = self.ground.queue(file)?.escalated(at.map(Target::from), escalation, from);
            self.ground.queued(file, &queue)
        });
        Ended(queued.map(|_written| Reply::Pass(Outcome::Escalated)))
    }
}
