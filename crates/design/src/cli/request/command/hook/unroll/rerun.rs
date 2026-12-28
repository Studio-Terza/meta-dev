use console_ports::Shown;
use file_ports::Location;
use gh_ports::{
    Attempted, CheckName, ChecksList, PullFiles, PullHead, PullNumber, Repository, RunAttempt, RunList, Viewed,
};
use machine::{Edge, Ended, Read, Request, State};
use machine_derive::{Asking, Next};
use newtype::Wrapping;

use super::super::super::Ground;
use super::super::super::emit::{Applying, Patched};
use super::super::reply::{Concluding, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Barred, Cause, Encoded, Given, Judgment, Local, Missed, Place, Queue, Target};
use crate::{HookEvent, Outcome};

#[derive(Next, Debug)]
pub enum Gate {
    Listing(Listing),
    Attempting(Attempting),
    Viewing(Viewing),
    Checking(Checking),
    Reading(Reading),
    Applying(Applying<Concluding>),
    Ended(Ended<Result<Reply, Failure>>),
}

#[derive(Debug)]
pub struct Merge<'ground> {
    pub pull: PullNumber,
    pub repository: Repository,
    pub ground: &'ground Ground,
    pub cwd: Place,
}

#[derive(Clone, Debug)]
struct Merging {
    pull: PullNumber,
    repository: Repository,
    directory: Location,
    specs: Option<Place>,
    queue: Option<Place>,
    from: Given,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Unread {
    Head,
    Runs,
    Attempt,
    Files,
    Checks,
}

#[derive(json_derive::Ours, serde::Serialize, strum::IntoStaticStr, Clone, Debug, PartialEq, Eq)]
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

#[derive(Asking, Debug)]
pub struct Heading {
    #[asks]
    head: PullHead,
    merging: Merging,
}

#[derive(Asking, Debug)]
pub struct Listing {
    #[asks]
    runs: RunList,
    merging: Merging,
}

#[derive(Asking, Debug)]
pub struct Attempting {
    #[asks]
    attempt: RunAttempt,
    rest: Vec<RunAttempt>,
    merging: Merging,
}

#[derive(Asking, Debug)]
pub struct Viewing {
    #[asks]
    files: PullFiles,
    merging: Merging,
}

#[derive(Asking, Debug)]
pub struct Checking {
    #[asks]
    checks: ChecksList,
    merging: Merging,
    viewed: Viewed,
}

#[derive(Asking, Debug)]
pub struct Reading {
    #[asks]
    specs: Vec<Read>,
    merging: Merging,
    barred: Barred,
}

impl Edge<Local> for Merge<'_> {
    type Next = Heading;

    fn take(self, local: Local) -> Heading {
        let Merge { pull, repository, ground, cwd } = self;
        let checkout = local.checkout.map_or(cwd, |given| ground.resolved(&given));
        let specs = local.specs.map(|given| ground.resolved(&given));
        let queue = local.queue.map(|given| ground.resolved(&given));
        let (from, directory) = (ground.rendered(&checkout), checkout.inner().clone());
        let head = PullHead { pull, repository: repository.clone(), directory: directory.clone() };
        Heading { head, merging: Merging { pull, repository, directory, specs, queue, from } }
    }
}

impl State for Heading {
    type Next = Gate;

    fn next(self, headed: <Self::Asks as Request>::Answer) -> Gate {
        let Heading { merging, .. } = self;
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
}

impl State for Listing {
    type Next = Gate;

    fn next(self, listed: <Self::Asks as Request>::Answer) -> Gate {
        let Listing { merging, .. } = self;
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> =
                    runs.iter().flat_map(|run| run.earlier(&merging.repository, &merging.directory)).collect();
                Gate::attempts(&attempts, merging)
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Runs }),
        }
    }
}

impl State for Attempting {
    type Next = Gate;

    fn next(self, attempted: <Self::Asks as Request>::Answer) -> Gate {
        let Attempting { rest, merging, .. } = self;
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => Gate::denied(&MergeDenial::Rerun { pull: merging.pull, gate }),
            Ok(None) => Gate::attempts(&rest, merging),
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Attempt }),
        }
    }
}

impl State for Viewing {
    type Next = Gate;

    fn next(self, answered: <Self::Asks as Request>::Answer) -> Gate {
        let Viewing { merging, .. } = self;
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
}

impl State for Checking {
    type Next = Gate;

    fn next(self, listed: <Self::Asks as Request>::Answer) -> Gate {
        let Checking { merging, viewed, .. } = self;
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
}

impl State for Reading {
    type Next = Gate;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Gate {
        let Reading { merging, barred, .. } = self;
        match (barred.judged(&Barred::specs(read)), &merging.queue) {
            (Judgment::Clear, _) => Gate::passed(),
            (Judgment::Refused(missed), _) => Gate::denied(&MergeDenial::Barred { pull: merging.pull, missed }),
            (Judgment::Signalled(missed), Some(file)) => {
                let cause = Cause::Missed(missed);
                let patch = Queue::escalation(Some(Target::Pull(merging.pull)), cause, &merging.from);
                let reply = Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)));
                Gate::Applying(Patched { file: file.clone(), patch }.take(Concluding::new(reply)))
            }
            (Judgment::Signalled(_missed), None) => Gate::Ended(Ended(Err(Failure::Unplaced))),
        }
    }
}

impl Gate {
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
