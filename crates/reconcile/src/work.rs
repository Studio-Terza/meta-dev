use std::time::Duration;

use dispatch_ports::Pid;
use gh_ports::{CommitSha, PullNumber, RunStatus as Status, Workflow};
use timer_ports::Elapsed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub running: Vec<Pid>,
    pub quiet: Elapsed,
    pub working: Working,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Working {
    Live,
    Idle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restart {
    Resume(Vec<Decision>),
    Replace { pids: Vec<Pid>, decisions: Vec<Decision> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Failed { pull: PullNumber, head: CommitSha, workflow: Workflow },
    Merged { pull: PullNumber },
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queued {
    Waiting,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Lately,
    Quiet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Checks {
    Running,
    Settled,
}

impl Session {
    const QUIET: Duration = Duration::from_mins(20);

    #[must_use]
    pub fn unheard(&self, decision: Decision, since: Elapsed) -> Option<Decision> {
        (since < self.quiet).then_some(decision)
    }

    #[must_use]
    pub fn waiting(&self, queued: Queued) -> Option<Decision> {
        match (queued, self.running.as_slice()) {
            (Queued::Waiting, []) => Some(Decision::Continue),
            (Queued::Waiting, [_, ..]) | (Queued::Empty, _) => None,
        }
    }

    #[must_use]
    pub fn restart(&self, statuses: impl IntoIterator<Item = Status>, decisions: &[Decision]) -> Option<Restart> {
        let heard = if Duration::from(self.quiet) < Session::QUIET { Heard::Lately } else { Heard::Quiet };
        let active = statuses.into_iter().find(|status| *status == Status::Active);
        let checks = active.map_or(Checks::Settled, |_running| Checks::Running);
        let pids = self.running.clone();
        let restart = match (pids.as_slice(), heard, checks, self.working) {
            ([], Heard::Quiet, _, _) => Some(Restart::Resume(decisions.to_vec())),
            ([_, ..], Heard::Quiet, Checks::Settled, Working::Idle) => {
                Some(Restart::Replace { pids, decisions: decisions.to_vec() })
            }
            (_, Heard::Lately, _, _)
            | ([_, ..], Heard::Quiet, _, Working::Live)
            | ([_, ..], Heard::Quiet, Checks::Running, Working::Idle) => None,
        };
        restart.filter(|_restart| !decisions.is_empty())
    }
}
