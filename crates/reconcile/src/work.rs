use std::time::Duration;

use dispatch_ports::Pid;
use gh_ports::RunStatus as Status;
use timer_ports::Elapsed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub running: Vec<Pid>,
    pub quiet: Elapsed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tending {
    Working,
    Resume,
    Replace(Vec<Pid>),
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
    pub fn tended(&self, statuses: impl IntoIterator<Item = Status>) -> Tending {
        let heard = if Duration::from(self.quiet) < Session::QUIET { Heard::Lately } else { Heard::Quiet };
        let active = statuses.into_iter().find(|status| *status == Status::Active);
        let checks = active.map_or(Checks::Settled, |_running| Checks::Running);
        match (self.running.as_slice(), heard, checks) {
            ([], Heard::Quiet, _) => Tending::Resume,
            ([_, ..], Heard::Quiet, Checks::Settled) => Tending::Replace(self.running.clone()),
            (_, Heard::Lately, _) | ([_, ..], Heard::Quiet, Checks::Running) => Tending::Working,
        }
    }
}
