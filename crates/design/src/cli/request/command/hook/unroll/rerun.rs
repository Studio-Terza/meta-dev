use std::fmt;

use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Location;
use gh_ports::{Attempted, CheckName, Head, PullHead, PullNumber, Run, RunAttempt, RunList};
use json_ports::JsonFailure;
use machine::{Ended, Next, State};

use super::super::reply::Reply;
use crate::cli::failure::Failure;
use crate::{HookEvent, Outcome};

#[derive(Next, Debug)]
pub(super) enum Gate {
    Listing(Listing),
    Attempting(Attempting),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Gate, by = Heading::headed)]
pub(super) struct Heading {
    #[asks]
    head: PullHead,
}

#[derive(State, Debug)]
#[state(to = Gate, by = Listing::listed)]
pub(super) struct Listing {
    #[asks]
    runs: RunList,
    pull: PullNumber,
}

#[derive(State, Debug)]
#[state(to = Gate, by = Attempting::attempted)]
pub(super) struct Attempting {
    #[asks]
    attempt: RunAttempt,
    rest: Vec<RunAttempt>,
    pull: PullNumber,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unread {
    Head,
    Runs,
    Attempt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Refusal {
    Rerun { pull: PullNumber, gate: CheckName },
    Unread { pull: PullNumber, step: Unread },
}

impl Heading {
    pub(super) fn new(pull: PullNumber, directory: Location) -> Heading {
        Heading { head: PullHead { pull, directory } }
    }

    fn headed(self, answered: Result<Head, Unanswered<JsonFailure>>) -> Gate {
        let PullHead { pull, directory } = self.head;
        match answered {
            Ok(head) => Gate::Listing(Listing { runs: RunList { commit: head.head(), directory }, pull }),
            Err(_unread) => Gate::refused(Refusal::Unread { pull, step: Unread::Head }),
        }
    }
}

impl Listing {
    fn listed(self, answered: Result<Vec<Run>, Unanswered<JsonFailure>>) -> Gate {
        let Listing { runs, pull } = self;
        match answered {
            Ok(listed) => {
                let attempts: Vec<RunAttempt> = listed.iter().flat_map(|run| run.earlier(&runs.directory)).collect();
                Gate::attempts(attempts, pull)
            }
            Err(_unread) => Gate::refused(Refusal::Unread { pull, step: Unread::Runs }),
        }
    }
}

impl Attempting {
    fn attempted(self, answered: Result<Attempted, Unanswered<JsonFailure>>) -> Gate {
        let Attempting { rest, pull, .. } = self;
        match answered.map(Attempted::gated) {
            Ok(Some(gate)) => Gate::refused(Refusal::Rerun { pull, gate }),
            Ok(None) => Gate::attempts(rest, pull),
            Err(_unread) => Gate::refused(Refusal::Unread { pull, step: Unread::Attempt }),
        }
    }
}

impl Gate {
    fn attempts(attempts: Vec<RunAttempt>, pull: PullNumber) -> Gate {
        let mut remaining = attempts.into_iter();
        match remaining.next() {
            Some(attempt) => Gate::Attempting(Attempting { attempt, rest: remaining.collect(), pull }),
            None => Gate::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
        }
    }

    fn refused(refusal: Refusal) -> Gate {
        Gate::Ended(Ended(Ok(Reply::Deny { reason: Shown::said(refusal) })))
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Unread::Head => "its head",
            Unread::Runs => "the runs on its head",
            Unread::Attempt => "an earlier attempt of a run on its head",
        })
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Rerun { pull, gate } => write!(
                formatter,
                "Refused: the green on #{pull}'s head came on a rerun after `{gate}` failed on that same head, and a \
                 rerun is no way past a gate. Do not merge it: fix what failed in a new head, or escalate."
            ),
            Refusal::Unread { pull, step } => write!(
                formatter,
                "Refused: {step} of #{pull} could not be read from gh, so whether its green came on a rerun after a \
                 gate failed is unknown. Run the merge again once gh answers."
            ),
        }
    }
}
