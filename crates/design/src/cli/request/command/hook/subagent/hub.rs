use std::fmt;
use std::str::FromStr;

use console_ports::Shown;
use design_messages::{FailedBefore, Failing, Reported};
use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    Attempted, BranchPull, Check, CheckName, ChecksList, ChecksWatch, Compare, Compared, Head, JobLog, Merge, Merging,
    MutantsDispatch, MutantsRuns, Opened, PullCreate, PullHead, PullMerging, PullNumber, Run, RunAttempt, RunList,
    State as Bucket,
};
use git_ports::Branch;
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::MissedMutant;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Commit, Fetch, Next, Read, Refusal, steps};
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::cites::{Cites, Unspelled};
use super::super::reply::Reply;
use super::boundary::{At, Branched, FailedJob, First, Pushed};
use super::desk::{Desk, Ending, Finished, Sent, Then, Unsettled};
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause as Escalation, Detail, Encoded, Job, Line, Place, Sha, Target, Title, UnreadStep};
use newtype::{Ours, Wrapping};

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
    branch: Branch,
    pushed: Pushed,
    passed: Vec<Target>,
    before: Vec<CheckName>,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Stalled {
    behind: PullNumber,
    head: Sha,
    lacking: Vec<Title>,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Logged {
    failed: PullNumber,
    head: Sha,
    jobs: Vec<Excerpt>,
}

#[derive(Ours, serde::Serialize, Debug)]
pub(super) struct Excerpt {
    check: CheckName,
    job: Job,
    lines: Vec<Line>,
}

#[derive(Next, Debug)]
pub(super) enum Merged<'ground> {
    Finished(Finished),
    Lacking(Lacking<'ground>),
    Gating(Gating<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Gated<'ground> {
    Polling(Polling<'ground>),
    Finding(Finding<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Found<'ground> {
    Finished(Finished),
    Polling(Polling<'ground>),
    Dispatching(Dispatching<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Polled<'ground> {
    Finished(Finished),
    Holding(Holding<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Held<'ground> {
    Finished(Finished),
    Judged(Judged<'ground>),
    Watching(Watching<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Judged<'ground> {
    Concluded(Concluded<'ground>),
    Running(Running<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Attempts<'ground> {
    Finished(Finished),
    Attempting(Attempting<'ground>),
    Concluded(Concluded<'ground>),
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

impl<'ground> Watched<'ground> {
    const WATCH: Timeout = Timeout::new(20 * 60);
    const POLL: Pause = Pause::new(10);
    const UNLOGGED: &'static str = "(the log could not be read)";

    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(&At::Pull(self.pushed)), Escalation::Unread(step), Vec::new())
    }

    fn listed(&self) -> ChecksList {
        ChecksList { pull: self.pushed.pull(), directory: self.checkout.inner().clone() }
    }

    fn dispatch(&self) -> MutantsDispatch {
        MutantsDispatch {
            branch: self.branch.clone(),
            pull: self.pushed.pull(),
            directory: self.checkout.inner().clone(),
        }
    }

    fn polling(self) -> Polling<'ground> {
        let deadline = Deadline::after(self.desk.start, Self::WATCH);
        Polling { checks: self.listed(), watched: self, deadline }
    }

    fn judged(self, verdict: Verdict) -> Judged<'ground> {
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

    fn attempts(self, attempts: &[RunAttempt], failing: Failing) -> Attempts<'ground> {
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

    fn concluded(self, ending: Ending, failing: Option<Failing>) -> Concluded<'ground> {
        let failed = |recorded: Option<Failing>| recorded.into_iter().map(Commit::of);
        match ending {
            Ending::Stop => {
                let reported =
                    self.desk.agent.map(|agent| Commit::of(Reported::new(self.pushed.pull(), agent.clone())));
                let commits = reported.into_iter().chain(failed(failing)).collect();
                Concluded::Finished(self.desk.cleared(&self.passed, commits))
            }
            Ending::MergeMain { lacking } => {
                let stalled =
                    Stalled { behind: self.pushed.pull(), head: Sha::new(self.pushed.head().to_string()), lacking };
                let reason = Encoded::told(&Shown::said(Stalled::TOLD), [&stalled]);
                Concluded::Finished(Desk::finished(Ok(Reply::Block { reason }), failed(failing).collect()))
            }
            Ending::Failing(jobs) => self.logging(jobs, Vec::new(), failing),
            Ending::Escalate(escalation) => {
                let commits = failed(failing).collect();
                Concluded::Finished(self.desk.escalated(Some(&At::Pull(self.pushed)), escalation, commits))
            }
        }
    }

    fn logging(self, jobs: Vec<FailedJob>, excerpts: Vec<Excerpt>, failing: Option<Failing>) -> Concluded<'ground> {
        if let Some(job) = jobs.first().map(FailedJob::job) {
            let log = JobLog { job, directory: self.checkout.inner().clone() };
            Concluded::Logging(Logging { log, jobs, excerpts, watched: self, failing })
        } else {
            let head = Sha::new(self.pushed.head().to_string());
            let logged = Logged { failed: self.pushed.pull(), head, jobs: excerpts };
            let reason = Encoded::told(&Shown::said(Logged::TOLD), [&logged]);
            let commits = failing.into_iter().map(Commit::of).collect();
            Concluded::Finished(Desk::finished(Ok(Reply::Block { reason }), commits))
        }
    }
}

impl<'ground> Checking<'ground> {
    pub(super) fn began(
        desk: Desk<'ground>,
        checkout: Place,
        branch: Branch,
        pushed: Pushed,
        passed: Vec<Target>,
    ) -> Checking<'ground> {
        let failed = Fetch(FailedBefore::new(pushed.pull(), pushed.head()));
        let merging = PullMerging { pull: pushed.pull(), directory: checkout.inner().clone() };
        let watched = Watched { desk, checkout, branch, pushed, passed, before: Vec::new() };
        Checking { failed, merging, unread: watched }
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
        let titled = read.ignoring(Ignored::Untitled).ok_or(UnreadStep::Spec).and_then(|spec| detail.titled(&spec));
        match titled {
            Ok(title) => {
                let create = PullCreate {
                    branch: opening.branched.branch().clone(),
                    title: title.to_string(),
                    body: body.to_string(),
                    directory: opening.checkout.inner().clone(),
                };
                Then::Next(Creating { create, opening })
            }
            Err(step) => Then::finished(opening.unread(step)),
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
    ) -> Then<Checking<'ground>> {
        match answered {
            Ok(opened) => {
                let Opening { desk, checkout, branched } = opening;
                let pushed = Pushed::new(Opened::pull(opened), branched.head());
                let passed = vec![Target::from(&pushed), Target::from(&branched)];
                Then::Next(Checking::began(desk, checkout, branched.branch().clone(), pushed, passed))
            }
            Err(_unread) => Then::finished(opening.unread(UnreadStep::Open)),
        }
    }

    #[asks(failed: Fetch<FailedBefore>, merging: PullMerging)]
    pub(super) fn checking(
        unread: Watched<'ground>,
        failed: Result<Vec<CheckName>, Refusal>,
        merging: Result<Merging, Unanswered<JsonFailure>>,
    ) -> Merged<'ground> {
        let watched = Watched { before: failed.ignoring(Ignored::Unremembered).unwrap_or_default(), ..unread };
        match merging.map(Merging::merge) {
            Ok(Merge::Stale) => {
                let compare =
                    Compare::Behind { head: watched.pushed.head(), directory: watched.checkout.inner().clone() };
                Merged::Lacking(Lacking { compare, watched })
            }
            Ok(Merge::Current) => Merged::Gating(Gating { checks: watched.listed(), watched }),
            Err(_unread) => Merged::Finished(watched.unread(UnreadStep::Mergeable)),
        }
    }

    #[asks(compare: Compare)]
    pub(super) fn lacking(
        watched: Watched<'ground>,
        compared: Result<Compared, Unanswered<JsonFailure>>,
    ) -> Concluded<'ground> {
        let lacking = compared
            .ignoring(Ignored::Unlacked)
            .map_or_default(|read| read.messages().iter().map(|message| First::from(message).title()).collect());
        watched.concluded(Ending::MergeMain { lacking }, None)
    }

    #[asks(checks: ChecksList)]
    pub(super) fn gating(
        watched: Watched<'ground>,
        listed: Result<Vec<Check>, Unanswered<JsonFailure>>,
    ) -> Gated<'ground> {
        let checks = listed.ignoring(Ignored::Unlisted).unwrap_or_default();
        if Verdict::started(&checks).is_some() {
            Gated::Polling(watched.polling())
        } else {
            let runs = MutantsRuns { branch: watched.branch.clone(), directory: watched.checkout.inner().clone() };
            Gated::Finding(Finding { runs, watched })
        }
    }

    #[asks(runs: MutantsRuns)]
    pub(super) fn finding(
        watched: Watched<'ground>,
        listed: Result<Vec<gh_ports::Running>, Unanswered<JsonFailure>>,
    ) -> Found<'ground> {
        match listed.map(|runs| runs.iter().map(gh_ports::Running::head).find(|head| *head == watched.pushed.head())) {
            Ok(Some(_started)) => Found::Polling(watched.polling()),
            Ok(None) => Found::Dispatching(Dispatching { dispatch: watched.dispatch(), watched }),
            Err(_unread) => Found::Finished(watched.unread(UnreadStep::Runs)),
        }
    }

    #[asks(dispatch: MutantsDispatch)]
    pub(super) fn dispatching(watched: Watched<'ground>, dispatched: Option<Ran>) -> Then<Polling<'ground>> {
        match dispatched.and_then(Ran::printed) {
            Some(_printed) => Then::Next(watched.polling()),
            None => Then::finished(watched.unread(UnreadStep::Dispatch)),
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
            (Ok(held), Some(read)) if held == watched.pushed.head() => Held::Judged(watched.judged(read)),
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

    #[asks(runs: RunList)]
    pub(super) fn running(
        watched: Watched<'ground>,
        failing: Failing,
        listed: Result<Vec<Run>, Unanswered<JsonFailure>>,
    ) -> Attempts<'ground> {
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> =
                    runs.iter().flat_map(|run| run.earlier(watched.checkout.inner())).collect();
                watched.attempts(&attempts, failing)
            }
            Err(_unread) => Attempts::Finished(watched.unread(UnreadStep::Runs)),
        }
    }

    #[asks(attempt: RunAttempt)]
    pub(super) fn attempting(
        rest: &[RunAttempt],
        watched: Watched<'ground>,
        failing: Failing,
        attempted: Result<Attempted, Unanswered<JsonFailure>>,
    ) -> Attempts<'ground> {
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => {
                Attempts::Concluded(watched.concluded(Ending::Escalate(Escalation::GatedRerun(gate)), Some(failing)))
            }
            Ok(None) => watched.attempts(rest, failing),
            Err(_unread) => Attempts::Finished(watched.unread(UnreadStep::Attempt)),
        }
    }

    #[asks(log: JobLog)]
    pub(super) fn logging(
        jobs: &[FailedJob],
        excerpts: Vec<Excerpt>,
        watched: Watched<'ground>,
        failing: Option<Failing>,
        ran: Option<Ran>,
    ) -> Concluded<'ground> {
        let log = ran.and_then(Ran::printed).unwrap_or_else(|| Printed::new(Watched::UNLOGGED.to_owned()));
        let (current, rest) = jobs.split_first().map_or_default(|(failed, rest)| (Some(failed.clone()), rest.to_vec()));
        let excerpted = current.map(|failed| Excerpt::excerpted(&failed, &log));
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

    fn excerpted(failed: &FailedJob, log: &Printed) -> Excerpt {
        let whole: Vec<String> = Lines::from(log.read()).into_iter().collect();
        let missed: Vec<String> = whole.iter().filter(|line| MissedMutant::read(line).is_some()).cloned().collect();
        let skipped = whole.len().saturating_sub(Excerpt::LINES);
        let lines = if missed.is_empty() { whole.into_iter().skip(skipped).collect() } else { missed };
        let job = Job::new(failed.job().to_string());
        Excerpt { check: failed.check().clone(), job, lines: lines.into_iter().map(Line::new).collect() }
    }
}

impl Body {
    const GENERATED: &'static str = "🤖 Generated with [Claude Code](https://claude.com/claude-code)";
}

impl FromStr for Body {
    type Err = Unspelled;

    fn from_str(text: &str) -> Result<Body, Unspelled> {
        let lines: Vec<String> = Lines::from(text).into_iter().collect();
        match lines.as_slice() {
            [spec, blank, generated] if blank.is_empty() && generated == Body::GENERATED => spec.parse().map(Body),
            _ => Err(Unspelled),
        }
    }
}

impl fmt::Display for Body {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}\n\n{}", self.0, Body::GENERATED)
    }
}

impl Stalled {
    const TOLD: &'static str = "The pull request below is behind main or conflicts with it, so its CI cannot land \
         it; lacking lists main's merges its head lacks. Merge origin/main, resolve any conflicts keeping both sides' \
         behaviour, push, then end with DONE #<pr> <full sha of the pushed head>.";
}

impl Logged {
    const TOLD: &'static str = "CI failed on the pull request below. Fix these jobs, whose log lines follow each, \
         push, then end with DONE #<pr> <full sha>.";
}
