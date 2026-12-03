use std::fmt;

use console_ports::Shown;
use design_messages::Reported;
use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    BranchPull, Check, ChecksList, ChecksWatch, Compare, Compared, Head, JobLog, Opened, PullCreate, PullHead,
    State as Bucket,
};
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::MissedMutant;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Boxed, Commit, Edge, Next, Read, Refusal, steps};
use reconcile::Action;
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::super::reconciling::{
    Escalations, Followed, Installs, Ledger, Merges, Observing, Reconciled, Reconciles,
};
use super::super::cites::Cites;
use super::super::reply::Reply;
use super::boundary::{At, Branched, FailedJob, Pushed};
use super::desk::{Desk, Finished, Sent, Then, Unsettled};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Cause as Escalation, Detail, Line, Place, Queue, Target, UnreadStep};
use newtype::Wrapping;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Green,
    Red(Vec<FailedJob>),
}

#[derive(Clone, Debug)]
pub(super) struct Body(Cites);

#[derive(Debug)]
pub(super) struct Opening<'ground> {
    desk: Desk<'ground>,
    checkout: Place,
    branched: Branched,
}

#[derive(Debug)]
pub(super) struct Watched<'ground> {
    desk: Desk<'ground>,
    checkout: Place,
    pushed: Pushed,
    passed: Vec<Target>,
}

#[derive(Debug)]
struct Moved {
    pushed: Pushed,
    followed: Followed,
}

#[derive(Debug)]
struct Logged {
    pushed: Pushed,
    jobs: Vec<Excerpt>,
}

#[derive(Debug)]
pub(super) struct Excerpt {
    failed: FailedJob,
    lines: Vec<Line>,
}

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Then<Polling<'ground>>, by = Awaiting::awaited)]
pub(super) struct Awaiting<'ground>(Watched<'ground>);

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Concluded<'ground>, by = Judging::judged)]
pub(super) struct Judging<'ground> {
    watched: Watched<'ground>,
    verdict: Verdict,
}

#[derive(Next, Debug)]
pub(super) enum Polled<'ground> {
    Finished(Finished),
    Holding(Holding<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Held<'ground> {
    Finished(Finished),
    Judging(Boxed<Observing<Judging<'ground>>>),
    Watching(Watching<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Concluded<'ground> {
    Finished(Finished),
    Logging(Logging<'ground>),
}

impl<'ground> Citing<'ground> {
    pub(super) fn began(desk: Desk<'ground>, checkout: Place, branched: Branched) -> Citing<'ground> {
        let compare = Compare::Ahead { head: branched.head(), directory: checkout.inner().clone() };
        Citing { compare, opening: Opening { desk, checkout, branched } }
    }
}

impl<'ground> Awaiting<'ground> {
    fn awaited(self, reconciled: Result<Reconciled, Failure>) -> Then<Polling<'ground>> {
        let Awaiting(watched) = self;
        let pull = watched.pushed.pull();
        let done = reconciled.ignoring(Ignored::Unreconciled);
        let refused = done.as_ref().is_some_and(|read| {
            read.refused()
                .any(|action| matches!(action, Action::Dispatch { pull: dispatched, .. } if *dispatched == pull))
        });
        let escalated = done.as_ref().and_then(|read| read.escalation(pull)).is_some();
        let moved = done.and_then(|read| read.followed().into_iter().find(|follow| follow.pull() == pull));
        match (refused, escalated, moved) {
            (true, _escalated, _moved) => Then::finished(watched.unread(UnreadStep::Dispatch)),
            (false, true, _moved) => Then::finished(Desk::finished(Ok(Reply::Pass(Outcome::Escalated)), Vec::new())),
            (false, false, Some(followed)) => {
                let reason = Shown::said(Moved { pushed: watched.pushed, followed });
                Then::finished(Desk::finished(Ok(Reply::Block { reason }), Vec::new()))
            }
            (false, false, None) => Then::Next(watched.polling()),
        }
    }
}

impl<'ground> Judging<'ground> {
    fn judged(self, reconciled: Result<Reconciled, Failure>) -> Concluded<'ground> {
        let Judging { watched, verdict } = self;
        let pull = watched.pushed.pull();
        let done = reconciled.ignoring(Ignored::Unreconciled);
        match (done.as_ref().and_then(|read| read.escalation(pull)), verdict) {
            (Some(_raised), _verdict) => {
                Concluded::Finished(Desk::finished(Ok(Reply::Pass(Outcome::Escalated)), Vec::new()))
            }
            (None, Verdict::Green) => {
                let reported = watched.desk.agent.map(|agent| Commit::of(Reported::new(pull, agent.clone())));
                Concluded::Finished(watched.desk.cleared(&watched.passed, reported.into_iter().collect()))
            }
            (None, Verdict::Red(jobs)) => watched.logging(jobs, Vec::new()),
        }
    }
}

impl<'ground> Watched<'ground> {
    const WATCH: Timeout = Timeout::new(20 * 60);
    const POLL: Pause = Pause::new(10);
    const UNLOGGED: &'static str = "(the log could not be read)";

    pub(super) fn began(
        desk: Desk<'ground>,
        checkout: Place,
        pushed: Pushed,
        passed: Vec<Target>,
    ) -> Boxed<Observing<Awaiting<'ground>>> {
        let watched = Watched { desk, checkout, pushed, passed };
        Boxed::new(watched.reconciled(Awaiting))
    }

    fn reconciled<K: Edge<Result<Reconciled, Failure>>>(self, then: impl FnOnce(Watched<'ground>) -> K) -> Observing<K>
    where
        K::Next: machine::Driven,
    {
        let checkout = self.checkout.clone();
        let from = self.desk.ground.rendered(&self.desk.directory);
        let escalations =
            self.desk.queue().map_or(Escalations::Withheld, |file| Escalations::Taken(Ledger { file, from }));
        let (merges, installs) = (Merges::Withheld, Installs::Withheld);
        Reconciles::begun(checkout, Queue::default(), Persistence::File, merges, installs, escalations, then(self))
    }

    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(&At::Pull(self.pushed)), Escalation::Unread(step), Vec::new())
    }

    fn listed(&self) -> ChecksList {
        ChecksList { pull: self.pushed.pull(), directory: self.checkout.inner().clone() }
    }

    fn polling(self) -> Polling<'ground> {
        let deadline = Deadline::after(self.desk.start, Self::WATCH);
        Polling { checks: self.listed(), watched: self, deadline }
    }

    fn logging(self, jobs: Vec<FailedJob>, excerpts: Vec<Excerpt>) -> Concluded<'ground> {
        if let Some(job) = jobs.first().map(FailedJob::job) {
            let log = JobLog { job, directory: self.checkout.inner().clone() };
            Concluded::Logging(Logging { log, jobs, excerpts, watched: self })
        } else {
            let reason = Shown::said(Logged { pushed: self.pushed, jobs: excerpts });
            Concluded::Finished(Desk::finished(Ok(Reply::Block { reason }), Vec::new()))
        }
    }
}

#[steps]
impl<'ground> Opening<'ground> {
    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(&At::Branch(self.branched.clone())), Escalation::Unread(step), Vec::new())
    }

    #[asks(compare: Compare)]
    pub(super) fn citing(
        opening: Opening<'ground>,
        compared: Result<Compared, Unanswered<JsonFailure>>,
    ) -> Then<Titling<'ground>> {
        let cites = match compared.map(Compared::messages) {
            Ok(messages) => messages.first().map(|_first| Cites::read(&messages)).ok_or(UnreadStep::Commits),
            Err(_unread) => Err(UnreadStep::Commits),
        };
        let titling = cites.and_then(|read| {
            let specs = opening.desk.local.specs.as_ref().ok_or(UnreadStep::NoSpecs)?;
            let detail = read.first().ok_or(UnreadStep::Spec)?.clone();
            let spec = Read(opening.desk.ground.resolved(&specs.spec(detail.project())).file());
            Ok((spec, Body(read), detail))
        });
        match titling {
            Ok((spec, body, detail)) => Then::Next(Titling { spec, opening, body, detail }),
            Err(step) => Then::finished(opening.unread(step)),
        }
    }

    #[asks(spec: Read)]
    pub(super) fn titling(
        opening: Opening<'ground>,
        body: &Body,
        detail: &Detail,
        read: Result<Text, Refusal>,
    ) -> Then<Creating<'ground>> {
        match read.ignoring(Ignored::Untitled).and_then(|spec| detail.titled(&spec)) {
            Some(title) => {
                let create = PullCreate {
                    branch: opening.branched.branch().clone(),
                    title: title.to_string(),
                    body: body.to_string(),
                    directory: opening.checkout.inner().clone(),
                };
                Then::Next(Creating { create, opening })
            }
            None => Then::finished(opening.unread(UnreadStep::Detail)),
        }
    }

    #[asks(create: PullCreate)]
    pub(super) fn creating(opening: Opening<'ground>, created: Option<Ran>) -> Then<Numbering<'ground>> {
        match created.and_then(Ran::printed) {
            Some(_printed) => {
                let pull = BranchPull {
                    branch: opening.branched.branch().clone(),
                    directory: opening.checkout.inner().clone(),
                };
                Then::Next(Numbering { pull, opening })
            }
            None => Then::finished(opening.unread(UnreadStep::Open)),
        }
    }

    #[asks(pull: BranchPull)]
    pub(super) fn numbering(
        opening: Opening<'ground>,
        answered: Result<Opened, Unanswered<JsonFailure>>,
    ) -> Then<Boxed<Observing<Awaiting<'ground>>>> {
        match answered {
            Ok(opened) => {
                let Opening { desk, checkout, branched } = opening;
                let pushed = Pushed::new(Opened::pull(opened), branched.head());
                let passed = vec![Target::from(&pushed), Target::from(&branched)];
                Then::Next(Watched::began(desk, checkout, pushed, passed))
            }
            Err(_unread) => Then::finished(opening.unread(UnreadStep::Open)),
        }
    }

    #[asks(checks: ChecksList)]
    pub(super) fn polling(
        watched: Watched<'ground>,
        deadline: Deadline,
        listed: Result<Vec<Check>, Unanswered<JsonFailure>>,
    ) -> Polled<'ground> {
        let read = listed.ignoring(Ignored::Unlisted).map_or(Ok(None), |checks| Verdict::read(&checks));
        match read {
            Ok(verdict) => {
                let head = PullHead { pull: watched.pushed.pull(), directory: watched.checkout.inner().clone() };
                Polled::Holding(Holding { head, watched, verdict, deadline })
            }
            Err(step) => Polled::Finished(watched.unread(step)),
        }
    }

    #[asks(head: PullHead)]
    pub(super) fn holding(
        watched: Watched<'ground>,
        verdict: Option<Verdict>,
        deadline: Deadline,
        viewed: Result<Head, Unanswered<JsonFailure>>,
    ) -> Held<'ground> {
        match (viewed.map(Head::head), verdict) {
            (Ok(held), Some(read)) if held == watched.pushed.head() => {
                Held::Judging(Boxed::new(watched.reconciled(|judged| Judging { watched: judged, verdict: read })))
            }
            (Ok(held), None) if held == watched.pushed.head() => {
                let watch = ChecksWatch { pull: watched.pushed.pull(), directory: watched.checkout.inner().clone() };
                Held::Watching(Watching { watch, watched, deadline })
            }
            (Ok(moved), _verdict) => {
                Held::Finished(Sent::ended(&At::Pull(watched.pushed), Unsettled::Unheld(Some(moved))))
            }
            (Err(_unread), _verdict) => Held::Finished(watched.unread(UnreadStep::Head)),
        }
    }

    #[asks(watch: ChecksWatch)]
    pub(super) fn watching(watched: Watched<'ground>, deadline: Deadline, _ran: Option<Ran>) -> Pausing<'ground> {
        Pausing { pause: Watched::POLL, watched, deadline }
    }

    #[asks(pause: Pause)]
    pub(super) fn pausing(watched: Watched<'ground>, deadline: Deadline, now: Wall) -> Then<Polling<'ground>> {
        match deadline.due(now) {
            Due::Pending => Then::Next(Polling { checks: watched.listed(), watched, deadline }),
            Due::Passed => Then::finished(watched.unread(UnreadStep::Overdue)),
        }
    }

    #[asks(log: JobLog)]
    pub(super) fn logging(
        jobs: &[FailedJob],
        excerpts: Vec<Excerpt>,
        watched: Watched<'ground>,
        ran: Option<Ran>,
    ) -> Concluded<'ground> {
        let log = ran.and_then(Ran::printed).unwrap_or_else(|| Printed::new(Watched::UNLOGGED.to_owned()));
        let (current, rest) = jobs.split_first().map_or_default(|(failed, rest)| (Some(failed.clone()), rest.to_vec()));
        let excerpted = current.map(|failed| Excerpt::excerpted(failed, &log));
        watched.logging(rest, excerpts.into_iter().chain(excerpted).collect())
    }
}

impl Verdict {
    const GATE: &'static str = "mutants";

    fn gate(checks: &[Check]) -> Option<&Check> {
        checks.iter().find(|check| check.name().to_string() == Verdict::GATE)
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
        write!(formatter, "{}\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)", self.0)
    }
}

impl fmt::Display for Moved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pull = self.pushed.pull();
        let head = self.pushed.head();
        match self.followed {
            Followed::Updated(_pull) => write!(
                formatter,
                "Pull request #{pull} at {head} was behind main, so it was updated from main on the remote. Pull its \
                 branch, then end with DONE #{pull} <full sha of the updated head>."
            ),
            Followed::Behind(_pull) => write!(
                formatter,
                "Pull request #{pull} at {head} is behind main and GitHub could not update it. Merge origin/main, \
                 resolve any conflicts keeping both sides' behaviour, push, then end with DONE #{pull} <full sha of \
                 the pushed head>."
            ),
        }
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
