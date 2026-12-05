use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::{Location, Text};
use gh_ports::{
    Attempted, Check, CheckName, ChecksList, Head, PullFiles, PullHead, PullNumber, Repository, Run, RunAttempt,
    RunList, Viewed,
};
use json_ports::JsonFailure;
use machine::{Ended, Next, Read, Refusal, steps};

use super::super::super::emit::{Applying, Emitted, Patched};
use super::super::reply::{Concluding, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Barred, Cause, Encoded, Given, Judgment, Missed, Place, Queue, Target};
use crate::{HookEvent, Outcome};

#[derive(Next, Debug)]
pub(super) enum Gate {
    Heading(Heading),
    Listing(Listing),
    Attempting(Attempting),
    Viewing(Viewing),
    Checking(Checking),
    Reading(Reading),
    Applying(Applying<Concluding>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Clone, Debug)]
pub(super) struct Merging {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
    pub specs: Option<Place>,
    pub queue: Option<Place>,
    pub from: Given,
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Unread {
    Head,
    Runs,
    Attempt,
    Files,
    Checks,
}

#[derive(newtype::Ours, serde::Serialize, strum::IntoStaticStr, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum MergeDenial {
    #[strum(serialize = "Refused: the green on the head of the pull request below came on a rerun after the gate \
                         below failed on that same head, and a rerun is no way past a gate. Do not merge it: fix \
                         what failed in a new head, or escalate.")]
    Rerun { pull: PullNumber, gate: CheckName },
    #[strum(serialize = "Refused: the step below of the pull request could not be read from gh, so whether its \
                         green came on a rerun after a gate failed, or whether its spec bars hold, is unknown. Run \
                         the merge again once gh answers.")]
    Unread { pull: PullNumber, step: Unread },
    #[strum(serialize = "Refused: a structural bar of a thesis the pull request cites is not met on its head; each \
                         is below. A structural bar is a check that must pass, so fix it in a new head. Missed \
                         signal bars, if any, are listed too; those alone would merge and be escalated.")]
    Barred { pull: PullNumber, missed: Vec<Missed> },
}

#[steps]
impl Gate {
    #[asks(head: PullHead)]
    pub(super) fn heading(merging: Merging, headed: Result<Head, Unanswered<JsonFailure>>) -> Gate {
        match headed {
            Ok(head) => {
                let runs = RunList {
                    commit: head.head(),
                    repository: merging.repository.clone(),
                    directory: merging.directory.clone(),
                };
                Gate::Listing(Listing { runs, merging })
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Head }),
        }
    }

    #[asks(runs: RunList)]
    pub(super) fn listing(merging: Merging, listed: Result<Vec<Run>, Unanswered<JsonFailure>>) -> Gate {
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> =
                    runs.iter().flat_map(|run| run.earlier(&merging.repository, &merging.directory)).collect();
                Gate::attempts(&attempts, merging)
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Runs }),
        }
    }

    #[asks(attempt: RunAttempt)]
    pub(super) fn attempting(
        rest: &[RunAttempt],
        merging: Merging,
        attempted: Result<Attempted, Unanswered<JsonFailure>>,
    ) -> Gate {
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => Gate::denied(&MergeDenial::Rerun { pull: merging.pull, gate }),
            Ok(None) => Gate::attempts(rest, merging),
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Attempt }),
        }
    }

    #[asks(files: PullFiles)]
    pub(super) fn viewing(merging: Merging, answered: Result<Viewed, Unanswered<JsonFailure>>) -> Gate {
        match answered {
            Ok(viewed) => {
                let checks = ChecksList {
                    pull: merging.pull,
                    repository: merging.repository.clone(),
                    directory: merging.directory.clone(),
                };
                Gate::Checking(Checking { checks, merging, viewed })
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Files }),
        }
    }

    #[asks(checks: ChecksList)]
    pub(super) fn checking(
        merging: Merging,
        viewed: Viewed,
        listed: Result<Vec<Check>, Unanswered<JsonFailure>>,
    ) -> Gate {
        match (listed, &merging.specs) {
            (Ok(checks), Some(folder)) => {
                let barred = Barred::new(merging.pull, viewed, &checks);
                let specs = barred.files().iter().map(|file| Read(folder.joined(file).file())).collect();
                Gate::Reading(Reading { specs, merging, barred })
            }
            (Ok(_checks), None) => Gate::passed(),
            (Err(_unread), _) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Checks }),
        }
    }

    #[asks(specs: Vec<Read>)]
    pub(super) fn reading(merging: &Merging, barred: &Barred, read: Vec<Result<Text, Refusal>>) -> Gate {
        match (barred.judged(&Barred::specs(read)), &merging.queue) {
            (Judgment::Clear, _) => Gate::passed(),
            (Judgment::Refused(missed), _) => Gate::denied(&MergeDenial::Barred { pull: merging.pull, missed }),
            (Judgment::Signalled(missed), Some(file)) => {
                let cause = Cause::Missed(missed);
                let patch = Queue::escalation(Some(Target::Pull(merging.pull)), cause, &merging.from);
                let reply = Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)));
                Gate::Applying(Emitted::patched(
                    Some(Patched { file: file.clone(), patch }),
                    Vec::new(),
                    Concluding::new(reply),
                ))
            }
            (Judgment::Signalled(_missed), None) => Gate::Ended(Ended(Err(Failure::Unplaced))),
        }
    }

    pub(super) fn begun(merging: Merging) -> Gate {
        let head = PullHead {
            pull: merging.pull,
            repository: merging.repository.clone(),
            directory: merging.directory.clone(),
        };
        Gate::Heading(Heading { head, merging })
    }

    fn attempts(attempts: &[RunAttempt], merging: Merging) -> Gate {
        let files = PullFiles {
            pull: merging.pull,
            repository: merging.repository.clone(),
            directory: merging.directory.clone(),
        };
        attempts.split_first().map_or(Gate::Viewing(Viewing { files, merging: merging.clone() }), |(attempt, rest)| {
            Gate::Attempting(Attempting { attempt: attempt.clone(), rest: rest.to_vec(), merging })
        })
    }

    fn passed() -> Gate {
        Gate::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)))))
    }

    fn denied(denial: &MergeDenial) -> Gate {
        let told = Shown::said(<&'static str>::from(denial));
        Gate::Ended(Ended(Ok(Reply::Deny { reason: Encoded::told(&told, [denial]) })))
    }
}
