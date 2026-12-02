use std::fmt;

use console_ports::Shown;
use design_messages::{CheckName, FailedBefore, Failing, Reported};
use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Files;
use gh_ports::{
    Attempted, BranchPull, Check, ChecksList, ChecksWatch, Compare, Compared, Head, JobLog, LabelEdit, Merge, Merging,
    MutantsRuns, Opened, PullCreate, PullHead, PullMerging, Run, RunAttempt, RunCancel, RunList, State as Bucket,
};
use git_ports::Branch;
use grammar::Grammar;
use grammar::detail::Delivery;
use grammar::lines::Lines;
use grammar::report::MissedMutant;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Ended, Next, State, Step};
use store_ports::Store;
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::reply::Reply;
use super::boundary::{At, Branched, FailedJob, First, Pushed};
use super::desk::{Desk, Ending, Sent, Unsettled};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause as Escalation, Detail, Line, Place, Target, Title, UnreadStep};
use crate::{HookEvent, Outcome};
use newtype::Wrapping;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
    Green,
    Red(Vec<FailedJob>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Labelled {
    Added,
    Removed,
}

#[derive(Clone, Debug)]
struct Body {
    spec: Detail,
    delivery: Delivery,
}

#[derive(Debug)]
struct Opening<'ground, F: Files, S: Store> {
    desk: Desk<'ground, F, S>,
    checkout: Place,
    branched: Branched,
}

#[derive(Debug)]
struct Watched<'ground, F: Files, S: Store> {
    desk: Desk<'ground, F, S>,
    checkout: Place,
    branch: Branch,
    pushed: Pushed,
    passed: Vec<Target>,
    before: Vec<CheckName>,
}

#[derive(Debug)]
struct Stalled {
    pushed: Pushed,
    lacking: Vec<Title>,
}

#[derive(Debug)]
struct Logged {
    pushed: Pushed,
    jobs: Vec<Excerpt>,
}

#[derive(Debug)]
struct Excerpt {
    failed: FailedJob,
    lines: Vec<Line>,
}

#[derive(State, Debug)]
#[state(to = Step<Creating<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Citing::cited)]
pub(super) struct Citing<'ground, F: Files, S: Store> {
    #[asks]
    compare: Compare,
    opening: Opening<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Step<Numbering<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Creating::created)]
pub(super) struct Creating<'ground, F: Files, S: Store> {
    #[asks]
    create: PullCreate,
    opening: Opening<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Step<Checking<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Numbering::found)]
pub(super) struct Numbering<'ground, F: Files, S: Store> {
    #[asks]
    pull: BranchPull,
    opening: Opening<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Merged<'ground, F, S>, by = Checking::merged)]
pub(super) struct Checking<'ground, F: Files, S: Store> {
    #[asks]
    merging: PullMerging,
    watched: Watched<'ground, F, S>,
}

#[derive(Next, Debug)]
pub(super) enum Merged<'ground, F: Files, S: Store> {
    Lacking(Lacking<'ground, F, S>),
    Gating(Gating<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Concluded<'ground, F, S>, by = Lacking::lacked)]
pub(super) struct Lacking<'ground, F: Files, S: Store> {
    #[asks]
    compare: Compare,
    watched: Watched<'ground, F, S>,
}

#[derive(Next, Debug)]
pub(super) enum Gated<'ground, F: Files, S: Store> {
    Polling(Polling<'ground, F, S>),
    Superseding(Superseding<'ground, F, S>),
}

#[derive(State, Debug)]
#[state(to = Cancelled<'ground, F, S>, by = Superseding::listed)]
pub(super) struct Superseding<'ground, F: Files, S: Store> {
    #[asks]
    runs: MutantsRuns,
    watched: Watched<'ground, F, S>,
}

#[derive(Next, Debug)]
pub(super) enum Cancelled<'ground, F: Files, S: Store> {
    Unlabelling(Unlabelling<'ground, F, S>),
    Cancelling(Cancelling<'ground, F, S>),
}

#[derive(State, Debug)]
#[state(to = Cancelled<'ground, F, S>, by = Cancelling::cancelled)]
pub(super) struct Cancelling<'ground, F: Files, S: Store> {
    #[asks]
    cancel: RunCancel,
    rest: Vec<RunCancel>,
    watched: Watched<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Gated<'ground, F, S>, by = Gating::gated)]
pub(super) struct Gating<'ground, F: Files, S: Store> {
    #[asks]
    checks: ChecksList,
    watched: Watched<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Labelling<'ground, F, S>, by = Unlabelling::unlabelled)]
pub(super) struct Unlabelling<'ground, F: Files, S: Store> {
    #[asks]
    edit: LabelEdit,
    watched: Watched<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Step<Polling<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Labelling::labelled)]
pub(super) struct Labelling<'ground, F: Files, S: Store> {
    #[asks]
    edit: LabelEdit,
    watched: Watched<'ground, F, S>,
}

#[derive(Next, Debug)]
pub(super) enum Polled<'ground, F: Files, S: Store> {
    Watching(Watching<'ground, F, S>),
    Holding(Holding<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Held<'ground, F, S>, by = Holding::held)]
pub(super) struct Holding<'ground, F: Files, S: Store> {
    #[asks]
    head: PullHead,
    watched: Watched<'ground, F, S>,
    verdict: Verdict,
}

#[derive(Next, Debug)]
pub(super) enum Held<'ground, F: Files, S: Store> {
    Judged(Judged<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Polled<'ground, F, S>, by = Polling::polled)]
pub(super) struct Polling<'ground, F: Files, S: Store> {
    #[asks]
    checks: ChecksList,
    watched: Watched<'ground, F, S>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(to = Pausing<'ground, F, S>, by = Watching::waited)]
pub(super) struct Watching<'ground, F: Files, S: Store> {
    #[asks]
    watch: ChecksWatch,
    watched: Watched<'ground, F, S>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(to = Step<Polling<'ground, F, S>, Result<Reply<'static>, Failure>>, by = Pausing::paused)]
pub(super) struct Pausing<'ground, F: Files, S: Store> {
    #[asks]
    pause: Pause,
    watched: Watched<'ground, F, S>,
    deadline: Deadline,
}

#[derive(Next, Debug)]
pub(super) enum Judged<'ground, F: Files, S: Store> {
    Running(Running<'ground, F, S>),
    Concluded(Concluded<'ground, F, S>),
}

#[derive(State, Debug)]
#[state(to = Attempts<'ground, F, S>, by = Running::ran)]
pub(super) struct Running<'ground, F: Files, S: Store> {
    #[asks]
    runs: RunList,
    watched: Watched<'ground, F, S>,
    failing: Failing,
}

#[derive(Next, Debug)]
pub(super) enum Attempts<'ground, F: Files, S: Store> {
    Attempting(Attempting<'ground, F, S>),
    Concluded(Concluded<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Attempts<'ground, F, S>, by = Attempting::attempted)]
pub(super) struct Attempting<'ground, F: Files, S: Store> {
    #[asks]
    attempt: RunAttempt,
    rest: Vec<RunAttempt>,
    watched: Watched<'ground, F, S>,
    failing: Failing,
}

#[derive(Next, Debug)]
pub(super) enum Concluded<'ground, F: Files, S: Store> {
    Logging(Logging<'ground, F, S>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Concluded<'ground, F, S>, by = Logging::logged)]
pub(super) struct Logging<'ground, F: Files, S: Store> {
    #[asks]
    log: JobLog,
    jobs: Vec<FailedJob>,
    excerpts: Vec<Excerpt>,
    watched: Watched<'ground, F, S>,
    failing: Option<Failing>,
}

impl<'ground, F: Files, S: Store> Citing<'ground, F, S> {
    pub(super) fn began(desk: Desk<'ground, F, S>, checkout: Place, branched: Branched) -> Citing<'ground, F, S> {
        let compare = Compare::Ahead { head: branched.head(), directory: checkout.inner().clone() };
        Citing { compare, opening: Opening { desk, checkout, branched } }
    }

    fn cited(
        self,
        compared: Result<Compared, Unanswered<JsonFailure>>,
    ) -> Step<Creating<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let opening = self.opening;
        let earliest = compared.map(|read| Compared::messages(read).first().map(First::from));
        let detail = match earliest {
            Err(_) | Ok(None) => Err(UnreadStep::Commits),
            Ok(Some(first)) => {
                first.spec().cloned().map(|spec| Body { spec, delivery: first.delivery() }).ok_or(UnreadStep::Spec)
            }
        };
        let titled = detail.and_then(|body| {
            let specs = opening.desk.local.specs.as_ref().ok_or(UnreadStep::NoSpecs)?;
            let title = opening.desk.ground.titled(specs, &body.spec).ok_or(UnreadStep::Detail)?;
            Ok((body, title))
        });
        match titled {
            Ok((body, title)) => {
                let create = PullCreate {
                    branch: opening.branched.branch().clone(),
                    title: title.to_string(),
                    body: body.to_string(),
                    directory: opening.checkout.inner().clone(),
                };
                Step::Next(Creating { create, opening })
            }
            Err(step) => Step::Ended(opening.unread(step)),
        }
    }
}

impl<F: Files, S: Store> Opening<'_, F, S> {
    fn unread(&self, step: UnreadStep) -> Ended<Result<Reply<'static>, Failure>> {
        self.desk.escalated(Some(&At::Branch(self.branched.clone())), Escalation::Unread(step))
    }
}

impl<'ground, F: Files, S: Store> Creating<'ground, F, S> {
    fn created(self, created: Option<Ran>) -> Step<Numbering<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let opening = self.opening;
        match created.and_then(Ran::printed) {
            Some(_printed) => {
                let pull = BranchPull {
                    branch: opening.branched.branch().clone(),
                    directory: opening.checkout.inner().clone(),
                };
                Step::Next(Numbering { pull, opening })
            }
            None => Step::Ended(opening.unread(UnreadStep::Open)),
        }
    }
}

impl<'ground, F: Files, S: Store> Numbering<'ground, F, S> {
    fn found(
        self,
        answered: Result<Opened, Unanswered<JsonFailure>>,
    ) -> Step<Checking<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let opening = self.opening;
        match answered {
            Ok(opened) => {
                let Opening { desk, checkout, branched } = opening;
                let pushed = Pushed::new(Opened::pull(opened), branched.head());
                let passed = vec![Target::from(&pushed), Target::from(&branched)];
                Step::Next(Checking::began(desk, checkout, branched.branch().clone(), pushed, passed))
            }
            Err(_unread) => Step::Ended(opening.unread(UnreadStep::Open)),
        }
    }
}

impl<'ground, F: Files, S: Store> Watched<'ground, F, S> {
    const WATCH: Timeout = Timeout::new(20 * 60);
    const POLL: Pause = Pause::new(10);
    const UNLOGGED: &'static str = "(the log could not be read)";

    fn unread(&self, step: UnreadStep) -> Ended<Result<Reply<'static>, Failure>> {
        self.desk.escalated(Some(&At::Pull(self.pushed)), Escalation::Unread(step))
    }

    fn listed(&self) -> ChecksList {
        ChecksList { pull: self.pushed.pull(), directory: self.checkout.inner().clone() }
    }

    fn labelled(&self, edit: Labelled) -> LabelEdit {
        let (pull, label, directory) = (self.pushed.pull(), Verdict::GATE.to_owned(), self.checkout.inner().clone());
        match edit {
            Labelled::Added => LabelEdit::Added { pull, label, directory },
            Labelled::Removed => LabelEdit::Removed { pull, label, directory },
        }
    }

    fn cancelling(self, cancels: &[RunCancel]) -> Cancelled<'ground, F, S> {
        match cancels.split_first() {
            Some((cancel, rest)) => {
                Cancelled::Cancelling(Cancelling { cancel: cancel.clone(), rest: rest.to_vec(), watched: self })
            }
            None => Cancelled::Unlabelling(Unlabelling { edit: self.labelled(Labelled::Removed), watched: self }),
        }
    }

    fn polling(self) -> Polling<'ground, F, S> {
        let deadline = Deadline::after(self.desk.start, Self::WATCH);
        Polling { checks: self.listed(), watched: self, deadline }
    }

    fn judged(self, verdict: Verdict) -> Judged<'ground, F, S> {
        let jobs = verdict.failed();
        let names = jobs.iter().map(|job| job.check().clone()).collect();
        let failing = Failing::new(self.pushed.pull(), self.pushed.head(), names);
        let repeated = jobs.iter().find(|job| self.before.contains(job.check())).map(|job| job.check().clone());
        match (repeated, jobs.first()) {
            (Some(check), _first) => {
                Judged::Concluded(self.concluded(Ending::Escalate(Escalation::RepeatFailure(check)), Some(failing)))
            }
            (None, Some(_first)) => Judged::Concluded(self.concluded(Ending::Failing(jobs), Some(failing))),
            (None, None) => {
                let runs = RunList { commit: self.pushed.head(), directory: self.checkout.inner().clone() };
                Judged::Running(Running { runs, watched: self, failing })
            }
        }
    }

    fn attempts(self, attempts: &[RunAttempt], failing: Failing) -> Attempts<'ground, F, S> {
        match attempts.split_first() {
            Some((attempt, rest)) => Attempts::Attempting(Attempting {
                attempt: attempt.clone(),
                rest: rest.to_vec(),
                watched: self,
                failing,
            }),
            None => Attempts::Concluded(self.concluded(Ending::Stop, Some(failing))),
        }
    }

    fn concluded(self, ending: Ending, failing: Option<Failing>) -> Concluded<'ground, F, S> {
        match ending {
            Ending::Stop => {
                let reported = self.desk.agent.map(|agent| Reported::new(self.pushed.pull(), agent.clone()));
                reported.map(|record| self.desk.ground.store().write(record).ignoring(Ignored::Unreported));
                Concluded::Ended(Ended(self.recorded(self.cleared(), failing)))
            }
            Ending::MergeMain { lacking } => {
                let reason = Shown::said(Stalled { pushed: self.pushed, lacking });
                Concluded::Ended(Ended(self.recorded(Ok(Reply::Block { reason }), failing)))
            }
            Ending::Failing(jobs) => self.logging(jobs, Vec::new(), failing),
            Ending::Escalate(escalation) => {
                let Ended(escalated) = self.desk.escalated(Some(&At::Pull(self.pushed)), escalation);
                Concluded::Ended(Ended(self.recorded(escalated, failing)))
            }
        }
    }

    fn logging(
        self,
        jobs: Vec<FailedJob>,
        excerpts: Vec<Excerpt>,
        failing: Option<Failing>,
    ) -> Concluded<'ground, F, S> {
        if let Some(job) = jobs.first().map(FailedJob::job) {
            let log = JobLog { job, directory: self.checkout.inner().clone() };
            Concluded::Logging(Logging { log, jobs, excerpts, watched: self, failing })
        } else {
            let reason = Shown::said(Logged { pushed: self.pushed, jobs: excerpts });
            Concluded::Ended(Ended(self.recorded(Ok(Reply::Block { reason }), failing)))
        }
    }

    fn recorded(
        &self,
        replied: Result<Reply<'static>, Failure>,
        failing: Option<Failing>,
    ) -> Result<Reply<'static>, Failure> {
        let reply = replied?;
        failing.map(|record| self.desk.ground.store().write(record).ignoring(Ignored::Unremembered));
        Ok(reply)
    }

    fn cleared(&self) -> Result<Reply<'static>, Failure> {
        let ground = self.desk.ground;
        let queued =
            self.desk.local.queue.as_ref().map(|file| ground.queue(file).map(|queue| (file, queue))).transpose()?;
        queued
            .and_then(|(file, queue)| {
                let cleared = queue.clone().cleared(&self.passed);
                (cleared != queue).then(|| ground.queued(file, &cleared))
            })
            .transpose()?;
        Ok(Reply::Pass(Outcome::Hooked(HookEvent::SubagentStop)))
    }
}

impl<'ground, F: Files, S: Store> Checking<'ground, F, S> {
    pub(super) fn began(
        desk: Desk<'ground, F, S>,
        checkout: Place,
        branch: Branch,
        pushed: Pushed,
        passed: Vec<Target>,
    ) -> Checking<'ground, F, S> {
        let failed = desk.ground.store().read(FailedBefore::new(pushed.pull(), pushed.head()));
        let before = failed.ignoring(Ignored::Unremembered).unwrap_or_default();
        let merging = PullMerging { pull: pushed.pull(), directory: checkout.inner().clone() };
        Checking { merging, watched: Watched { desk, checkout, branch, pushed, passed, before } }
    }

    fn merged(self, merging: Result<Merging, Unanswered<JsonFailure>>) -> Merged<'ground, F, S> {
        let watched = self.watched;
        match merging.map(Merging::merge) {
            Ok(Merge::Stale) => {
                let compare =
                    Compare::Behind { head: watched.pushed.head(), directory: watched.checkout.inner().clone() };
                Merged::Lacking(Lacking { compare, watched })
            }
            Ok(Merge::Current) => Merged::Gating(Gating { checks: watched.listed(), watched }),
            Err(_unread) => Merged::Ended(watched.unread(UnreadStep::Mergeable)),
        }
    }
}

impl<'ground, F: Files, S: Store> Lacking<'ground, F, S> {
    fn lacked(self, compared: Result<Compared, Unanswered<JsonFailure>>) -> Concluded<'ground, F, S> {
        let lacking = compared
            .ignoring(Ignored::Unlacked)
            .map_or_default(|read| read.messages().iter().map(|message| First::from(message).title()).collect());
        self.watched.concluded(Ending::MergeMain { lacking }, None)
    }
}

impl<'ground, F: Files, S: Store> Gating<'ground, F, S> {
    fn gated(self, listed: Result<Vec<Check>, Unanswered<JsonFailure>>) -> Gated<'ground, F, S> {
        let checks = listed.ignoring(Ignored::Unlisted).unwrap_or_default();
        let watched = self.watched;
        if Verdict::started(&checks).is_some() {
            Gated::Polling(watched.polling())
        } else {
            let runs = MutantsRuns { branch: watched.branch.clone(), directory: watched.checkout.inner().clone() };
            Gated::Superseding(Superseding { runs, watched })
        }
    }
}

impl<'ground, F: Files, S: Store> Superseding<'ground, F, S> {
    fn listed(self, listed: Result<Vec<gh_ports::Running>, Unanswered<JsonFailure>>) -> Cancelled<'ground, F, S> {
        let watched = self.watched;
        let runs = listed.ignoring(Ignored::Unsuperseded).unwrap_or_default();
        let cancels: Vec<RunCancel> =
            runs.iter().filter_map(|run| run.superseded(watched.pushed.head(), watched.checkout.inner())).collect();
        watched.cancelling(&cancels)
    }
}

impl<'ground, F: Files, S: Store> Cancelling<'ground, F, S> {
    fn cancelled(self, _cancelled: Option<Ran>) -> Cancelled<'ground, F, S> {
        self.watched.cancelling(&self.rest)
    }
}

impl<'ground, F: Files, S: Store> Unlabelling<'ground, F, S> {
    fn unlabelled(self, _unlabelled: Option<Ran>) -> Labelling<'ground, F, S> {
        Labelling { edit: self.watched.labelled(Labelled::Added), watched: self.watched }
    }
}

impl<'ground, F: Files, S: Store> Labelling<'ground, F, S> {
    fn labelled(self, labelled: Option<Ran>) -> Step<Polling<'ground, F, S>, Result<Reply<'static>, Failure>> {
        match labelled.and_then(Ran::printed) {
            Some(_printed) => Step::Next(self.watched.polling()),
            None => Step::Ended(self.watched.unread(UnreadStep::Label)),
        }
    }
}

impl<'ground, F: Files, S: Store> Polling<'ground, F, S> {
    fn polled(self, listed: Result<Vec<Check>, Unanswered<JsonFailure>>) -> Polled<'ground, F, S> {
        let Polling { watched, deadline, .. } = self;
        let read = listed.ignoring(Ignored::Unlisted).map_or(Ok(None), |checks| Verdict::read(&checks));
        match read {
            Ok(Some(verdict)) => {
                let head = PullHead { pull: watched.pushed.pull(), directory: watched.checkout.inner().clone() };
                Polled::Holding(Holding { head, watched, verdict })
            }
            Ok(None) => {
                let watch = ChecksWatch { pull: watched.pushed.pull(), directory: watched.checkout.inner().clone() };
                Polled::Watching(Watching { watch, watched, deadline })
            }
            Err(step) => Polled::Ended(watched.unread(step)),
        }
    }
}

impl<'ground, F: Files, S: Store> Holding<'ground, F, S> {
    fn held(self, viewed: Result<Head, Unanswered<JsonFailure>>) -> Held<'ground, F, S> {
        let Holding { watched, verdict, .. } = self;
        match viewed.map(Head::head) {
            Ok(held) if held == watched.pushed.head() => Held::Judged(watched.judged(verdict)),
            Ok(moved) => Held::Ended(Sent::ended(&At::Pull(watched.pushed), Unsettled::Unheld(Some(moved)))),
            Err(_unread) => Held::Ended(watched.unread(UnreadStep::Head)),
        }
    }
}

impl<'ground, F: Files, S: Store> Watching<'ground, F, S> {
    fn waited(self, _watched: Option<Ran>) -> Pausing<'ground, F, S> {
        Pausing { pause: Watched::<F, S>::POLL, watched: self.watched, deadline: self.deadline }
    }
}

impl<'ground, F: Files, S: Store> Pausing<'ground, F, S> {
    fn paused(self, now: Wall) -> Step<Polling<'ground, F, S>, Result<Reply<'static>, Failure>> {
        let Pausing { watched, deadline, .. } = self;
        match deadline.due(now) {
            Due::Pending => Step::Next(Polling { checks: watched.listed(), watched, deadline }),
            Due::Passed => Step::Ended(watched.unread(UnreadStep::Overdue)),
        }
    }
}

impl<'ground, F: Files, S: Store> Running<'ground, F, S> {
    fn ran(self, listed: Result<Vec<Run>, Unanswered<JsonFailure>>) -> Attempts<'ground, F, S> {
        let Running { watched, failing, .. } = self;
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> =
                    runs.iter().flat_map(|run| run.earlier(watched.checkout.inner())).collect();
                watched.attempts(&attempts, failing)
            }
            Err(_unread) => Attempts::Ended(watched.unread(UnreadStep::Runs)),
        }
    }
}

impl<'ground, F: Files, S: Store> Attempting<'ground, F, S> {
    fn attempted(self, attempted: Result<Attempted, Unanswered<JsonFailure>>) -> Attempts<'ground, F, S> {
        let Attempting { rest, watched, failing, .. } = self;
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => {
                Attempts::Concluded(watched.concluded(Ending::Escalate(Escalation::GatedRerun(gate)), Some(failing)))
            }
            Ok(None) => watched.attempts(&rest, failing),
            Err(_unread) => Attempts::Ended(watched.unread(UnreadStep::Attempt)),
        }
    }
}

impl<'ground, F: Files, S: Store> Logging<'ground, F, S> {
    fn logged(self, ran: Option<Ran>) -> Concluded<'ground, F, S> {
        let Logging { jobs, excerpts, watched, failing, .. } = self;
        let log = ran.and_then(Ran::printed).unwrap_or_else(|| Printed::new(Watched::<F, S>::UNLOGGED.to_owned()));
        let (current, rest) = jobs.split_first().map_or_default(|(failed, rest)| (Some(failed.clone()), rest.to_vec()));
        let excerpted = current.map(|failed| Excerpt::excerpted(failed, &log));
        watched.logging(rest, excerpts.into_iter().chain(excerpted).collect(), failing)
    }
}

impl Verdict {
    const GATE: &'static str = "mutants";

    const PLAN: &'static str = "mutants-plan";

    fn gate(checks: &[Check]) -> Option<&Check> {
        checks.iter().find(|check| check.name().to_string() == Verdict::GATE)
    }

    fn started(checks: &[Check]) -> Option<&CheckName> {
        checks
            .iter()
            .filter_map(Check::started)
            .find(|name| [Verdict::PLAN, Verdict::GATE].contains(&name.to_string().as_str()))
    }

    fn read(checks: &[Check]) -> Result<Option<Verdict>, UnreadStep> {
        let failed = checks
            .iter()
            .filter(|check| check.state() == Bucket::Failed)
            .map(|check| check.job().map(|job| FailedJob::new(check.name().clone(), job)))
            .collect::<Option<Vec<FailedJob>>>()
            .ok_or(UnreadStep::Checks)?;
        let settled = Verdict::gate(checks).is_some() && checks.iter().all(|check| check.state() == Bucket::Passed);
        Ok(match failed.first() {
            Some(_first) => Some(Verdict::Red(failed)),
            None => settled.then_some(Verdict::Green),
        })
    }

    fn failed(self) -> Vec<FailedJob> {
        match self {
            Verdict::Green => Vec::new(),
            Verdict::Red(jobs) => jobs,
        }
    }
}

impl Excerpt {
    const LINES: usize = 40;

    fn excerpted(failed: FailedJob, log: &Printed) -> Excerpt {
        let whole: Vec<String> = Lines::from(log.read()).into_iter().collect();
        let missed: Vec<String> = whole.iter().filter(|line| MissedMutant::read(line).is_some()).cloned().collect();
        let skipped = whole.len().saturating_sub(Excerpt::LINES);
        let lines = if missed.is_empty() { whole.into_iter().skip(skipped).collect() } else { missed };
        Excerpt { failed, lines: lines.into_iter().map(Line::new).collect() }
    }
}

impl fmt::Display for Body {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "spec: {}{}\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)",
            self.spec, self.delivery
        )
    }
}

impl fmt::Display for Stalled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pull = self.pushed.pull();
        write!(
            formatter,
            "Pull request #{pull} at {} is behind main or conflicts with it, so its CI cannot land it. Merge \
             origin/main, resolve any conflicts keeping both sides' behaviour, push, then end with DONE #{pull} <full \
             sha of the pushed head>.",
            self.pushed.head()
        )?;
        self.lacking.first().map_or(Ok(()), |_first| {
            write!(formatter, "\nMain has these merges the head lacks:")?;
            self.lacking.iter().try_for_each(|title| write!(formatter, "\n- {title}"))
        })
    }
}

impl fmt::Display for Logged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pull = self.pushed.pull();
        writeln!(
            formatter,
            "CI failed on #{pull} at {}. Fix these jobs, push, then end with DONE #{pull} <full sha>.",
            self.pushed.head()
        )?;
        self.jobs.iter().try_for_each(|Excerpt { failed, lines }| {
            write!(formatter, "\n{} (job {}):\n", failed.check(), failed.job())?;
            lines.iter().try_for_each(|line| writeln!(formatter, "{line}"))
        })
    }
}
