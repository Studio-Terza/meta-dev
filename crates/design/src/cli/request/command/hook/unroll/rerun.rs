use console_ports::Shown;
use gh_ports::{
    Attempted, CheckName, ChecksList, PullFiles, PullHead, PullNumber, Repository, RunAttempt, RunList, Viewed,
};
use machine::{Edge, Ended, Read, Request, State};
use machine_derive::{Asking, Next};

use super::super::super::Ground;
use super::super::super::emit::{Applying, Patched};
use super::super::reply::{Concluding, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Barred, Cause, Encoded, Given, Judgment, Local, Missed, Origin, Place, Queue, Target};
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
    pull: PullNumber,
    repository: Repository,
    ground: &'ground Ground,
    cwd: Place,
}

#[derive(Clone, Debug)]
struct Merging {
    pull: PullNumber,
    origin: Origin,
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

impl<'ground> Merge<'ground> {
    pub fn new(pull: PullNumber, repository: Repository, ground: &'ground Ground, cwd: Place) -> Merge<'ground> {
        Merge { pull, repository, ground, cwd }
    }
}

impl Edge<Local> for Merge<'_> {
    type Next = Heading;

    fn take(self, local: Local) -> Heading {
        let Merge { pull, repository, ground, cwd } = self;
        let origin = ground.merging(&local, cwd, repository);
        let (specs, queue, from) = (ground.specs(&local), ground.queue(&local), ground.origined(&origin));
        Heading { head: origin.head(pull), merging: Merging { pull, origin, specs, queue, from } }
    }
}

impl State for Heading {
    type Next = Gate;

    fn next(self, headed: <Self::Asks as Request>::Answer) -> Gate {
        let Heading { merging, .. } = self;
        match headed {
            Ok(head) => Gate::Listing(Listing { runs: merging.origin.runs(head.head()), merging }),
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: merging.pull, step: Unread::Head }),
        }
    }
}

impl State for Listing {
    type Next = Gate;

    fn next(self, listed: <Self::Asks as Request>::Answer) -> Gate {
        let Listing { merging, .. } = self;
        match listed {
            Ok(runs) => Gate::attempts(&merging.origin.earlier(&runs), merging),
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
            Ok(viewed) => Gate::Checking(Checking { checks: merging.origin.checks(merging.pull), merging, viewed }),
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
                let specs = barred.files().iter().map(|file| Read::new(folder.joined(file).file())).collect();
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
                Gate::Applying(Patched::new(file.clone(), patch).take(Concluding::new(reply)))
            }
            (Judgment::Signalled(_missed), None) => Gate::Ended(Ended::new(Err(Failure::Unplaced))),
        }
    }
}

impl Gate {
    fn attempts(attempts: &[RunAttempt], merging: Merging) -> Gate {
        let files = merging.origin.files(merging.pull);
        attempts.split_first().map_or(Gate::Viewing(Viewing { files, merging: merging.clone() }), |(attempt, rest)| {
            Gate::Attempting(Attempting { attempt: attempt.clone(), rest: rest.to_vec(), merging })
        })
    }

    fn passed() -> Gate {
        Gate::Ended(Ended::new(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)))))
    }

    fn denied(denial: &MergeDenial) -> Gate {
        let told = Shown::said(<&'static str>::from(denial));
        Gate::Ended(Ended::new(Ok(Reply::Deny { reason: Encoded::told(&told, [denial]) })))
    }
}
