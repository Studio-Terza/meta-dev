use std::time::Duration;

use dispatch_ports::Pid;
use gh_ports::{CommitSha, PullNumber, RunStatus as Status, Workflow};
use timer_ports::Elapsed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub running: Vec<Pid>,
    pub quiet: Elapsed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restart {
    Resume(Vec<Decision>),
    Replace(Vec<Pid>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Failed { pull: PullNumber, head: CommitSha, workflow: Workflow },
    Merged { pull: PullNumber },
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
    pub fn restart(&self, statuses: impl IntoIterator<Item = Status>, decisions: Vec<Decision>) -> Option<Restart> {
        let heard = if Duration::from(self.quiet) < Session::QUIET { Heard::Lately } else { Heard::Quiet };
        let active = statuses.into_iter().find(|status| *status == Status::Active);
        let checks = active.map_or(Checks::Settled, |_running| Checks::Running);
        match (self.running.as_slice(), heard, checks) {
            ([], Heard::Quiet, _) => (!decisions.is_empty()).then_some(Restart::Resume(decisions)),
            ([_, ..], Heard::Quiet, Checks::Settled) => Some(Restart::Replace(self.running.clone())),
            (_, Heard::Lately, _) | ([_, ..], Heard::Quiet, Checks::Running) => None,
        }
    }
}
