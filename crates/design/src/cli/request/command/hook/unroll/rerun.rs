use std::collections::BTreeSet;

use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::{Location, Text};
use gh_ports::{
    Attempted, Check, CheckName, ChecksList, Head, PullFiles, PullHead, PullNumber, Run, RunAttempt, RunList,
    State as Bucket, Viewed,
};
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::spec_line::SpecLine;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Ended, Next, Read, Refusal, steps};
use newtype::Wrapping;
use toml_ports::Toml;

use super::super::super::emit::{Applying, Emitted, Patched};
use super::super::reply::{Concluding, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause, Detail, Encoded, Given, Missed, Place, Queue, Spec, Target};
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
pub(super) struct Barring {
    pub pull: PullNumber,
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
    pub(super) fn heading(barring: Barring, headed: Result<Head, Unanswered<JsonFailure>>) -> Gate {
        match headed {
            Ok(head) => {
                let runs = RunList { commit: head.head(), directory: barring.directory.clone() };
                Gate::Listing(Listing { runs, barring })
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: barring.pull, step: Unread::Head }),
        }
    }

    #[asks(runs: RunList)]
    pub(super) fn listing(barring: Barring, listed: Result<Vec<Run>, Unanswered<JsonFailure>>) -> Gate {
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> = runs.iter().flat_map(|run| run.earlier(&barring.directory)).collect();
                Gate::attempts(&attempts, barring)
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: barring.pull, step: Unread::Runs }),
        }
    }

    #[asks(attempt: RunAttempt)]
    pub(super) fn attempting(
        rest: &[RunAttempt],
        barring: Barring,
        attempted: Result<Attempted, Unanswered<JsonFailure>>,
    ) -> Gate {
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => Gate::denied(&MergeDenial::Rerun { pull: barring.pull, gate }),
            Ok(None) => Gate::attempts(rest, barring),
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: barring.pull, step: Unread::Attempt }),
        }
    }

    #[asks(files: PullFiles)]
    pub(super) fn viewing(barring: Barring, answered: Result<Viewed, Unanswered<JsonFailure>>) -> Gate {
        match answered {
            Ok(viewed) => {
                let checks = ChecksList { pull: barring.pull, directory: barring.directory.clone() };
                Gate::Checking(Checking { checks, barring, viewed })
            }
            Err(_unread) => Gate::denied(&MergeDenial::Unread { pull: barring.pull, step: Unread::Files }),
        }
    }

    #[asks(checks: ChecksList)]
    pub(super) fn checking(
        barring: Barring,
        viewed: Viewed,
        listed: Result<Vec<Check>, Unanswered<JsonFailure>>,
    ) -> Gate {
        match (listed, &barring.specs) {
            (Ok(checks), Some(folder)) => {
                let green = checks.iter().filter(|check| check.state() == Bucket::Passed);
                let passed: Vec<CheckName> = green.map(|check| check.name().clone()).collect();
                let cited = Gate::cited(&viewed);
                let files: BTreeSet<Given> =
                    cited.iter().map(|detail| Given::default().spec(detail.project())).collect();
                let specs = files.iter().map(|file| Read(folder.joined(file).file())).collect();
                Gate::Reading(Reading { specs, barring, viewed, passed, cited })
            }
            (Ok(_checks), None) => Gate::passed(),
            (Err(_unread), _) => Gate::denied(&MergeDenial::Unread { pull: barring.pull, step: Unread::Checks }),
        }
    }

    #[asks(specs: Vec<Read>)]
    pub(super) fn reading(
        barring: &Barring,
        viewed: &Viewed,
        passed: &[CheckName],
        cited: &[Detail],
        read: Vec<Result<Text, Refusal>>,
    ) -> Gate {
        let texts = read.into_iter().filter_map(|text| text.ignoring(Ignored::Unbarred));
        let specs: Vec<Spec> = texts.filter_map(|text| Toml::read(text.read()).ignoring(Ignored::Unbarred)).collect();
        let entries =
            cited.iter().filter_map(|detail| specs.iter().find_map(|spec| spec.entry(detail)).zip(Some(detail)));
        let missed: Vec<Missed> = entries.flat_map(|(entry, detail)| entry.missed(detail, viewed, passed)).collect();
        match (missed.iter().find_map(Missed::unpassed), missed.is_empty(), &barring.queue) {
            (Some(_unpassed), _, _) => Gate::denied(&MergeDenial::Barred { pull: barring.pull, missed }),
            (None, true, _) => Gate::passed(),
            (None, false, Some(file)) => {
                let cause = Cause::Missed(missed);
                let patch = Queue::escalation(Some(Target::Pull(barring.pull)), cause, &barring.from);
                let reply = Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)));
                Gate::Applying(Emitted::patched(
                    Some(Patched { file: file.clone(), patch }),
                    Vec::new(),
                    Concluding::new(reply),
                ))
            }
            (None, false, None) => Gate::Ended(Ended(Err(Failure::Unplaced))),
        }
    }

    pub(super) fn begun(barring: Barring) -> Gate {
        Gate::Heading(Heading { head: PullHead { pull: barring.pull, directory: barring.directory.clone() }, barring })
    }

    fn attempts(attempts: &[RunAttempt], barring: Barring) -> Gate {
        let files = PullFiles { pull: barring.pull, directory: barring.directory.clone() };
        attempts.split_first().map_or(Gate::Viewing(Viewing { files, barring: barring.clone() }), |(attempt, rest)| {
            Gate::Attempting(Attempting { attempt: attempt.clone(), rest: rest.to_vec(), barring })
        })
    }

    fn cited(viewed: &Viewed) -> Vec<Detail> {
        let first = Lines::from(viewed.body().inner().as_str()).into_iter().next().unwrap_or_default();
        SpecLine::read(&first).map_or_default(|line| line.cited().iter().copied().map(Detail::from).collect())
    }

    fn passed() -> Gate {
        Gate::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)))))
    }

    fn denied(denial: &MergeDenial) -> Gate {
        let told = Shown::said(<&'static str>::from(denial));
        Gate::Ended(Ended(Ok(Reply::Deny { reason: Encoded::told(&told, [denial]) })))
    }
}
