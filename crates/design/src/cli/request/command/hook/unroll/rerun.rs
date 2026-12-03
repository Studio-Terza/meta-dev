use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Location;
use gh_ports::{Attempted, CheckName, Head, PullHead, PullNumber, Run, RunAttempt, RunList};
use json_ports::JsonFailure;
use machine::{Ended, Next, steps};

use super::super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::Encoded;
use crate::{HookEvent, Outcome};

#[derive(Next, Debug)]
pub(super) enum Gate {
    Heading(Heading),
    Listing(Listing),
    Attempting(Attempting),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Unread {
    Head,
    Runs,
    Attempt,
}

#[derive(newtype::Ours, serde::Serialize, strum::IntoStaticStr, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum MergeDenial {
    #[strum(serialize = "Refused: the green on the head of the pull request below came on a rerun after the gate \
                         below failed on that same head, and a rerun is no way past a gate. Do not merge it: fix \
                         what failed in a new head, or escalate.")]
    Rerun { pull: PullNumber, gate: CheckName },
    #[strum(serialize = "Refused: the step below of the pull request could not be read from gh, so whether its \
                         green came on a rerun after a gate failed is unknown. Run the merge again once gh answers.")]
    Unread { pull: PullNumber, step: Unread },
}

#[steps]
impl Gate {
    #[asks(head: PullHead)]
    pub(super) fn heading(
        pull: PullNumber,
        directory: Location,
        headed: Result<Head, Unanswered<JsonFailure>>,
    ) -> Gate {
        match headed {
            Ok(head) => {
                let runs = RunList { commit: head.head(), directory: directory.clone() };
                Gate::Listing(Listing { runs, pull, directory })
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull, step: Unread::Head }),
        }
    }

    #[asks(runs: RunList)]
    pub(super) fn listing(
        pull: PullNumber,
        directory: &Location,
        listed: Result<Vec<Run>, Unanswered<JsonFailure>>,
    ) -> Gate {
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> = runs.iter().flat_map(|run| run.earlier(directory)).collect();
                Gate::attempts(&attempts, pull)
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull, step: Unread::Runs }),
        }
    }

    #[asks(attempt: RunAttempt)]
    pub(super) fn attempting(
        rest: &[RunAttempt],
        pull: PullNumber,
        attempted: Result<Attempted, Unanswered<JsonFailure>>,
    ) -> Gate {
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => Gate::denied(&MergeDenial::Rerun { pull, gate }),
            Ok(None) => Gate::attempts(rest, pull),
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull, step: Unread::Attempt }),
        }
    }

    pub(super) fn begun(pull: PullNumber, directory: Location) -> Gate {
        Gate::Heading(Heading { head: PullHead { pull, directory: directory.clone() }, pull, directory })
    }

    fn attempts(attempts: &[RunAttempt], pull: PullNumber) -> Gate {
        match attempts.split_first() {
            Some((attempt, rest)) => {
                Gate::Attempting(Attempting { attempt: attempt.clone(), rest: rest.to_vec(), pull })
            }
            None => Gate::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
        }
    }

    fn denied(denial: &MergeDenial) -> Gate {
        let told = Shown::said(<&'static str>::from(denial));
        Gate::Ended(Ended(Ok(Reply::Deny { reason: Encoded::told(&told, [denial]) })))
    }
}
