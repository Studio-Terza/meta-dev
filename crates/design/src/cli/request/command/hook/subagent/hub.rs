use std::fmt;

use console_ports::Shown;
use design_messages::{FailedBefore, Failing, Reported};
use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    Attempted, BranchPull, Check, CheckName, ChecksList, ChecksWatch, Compare, Compared, Head, JobLog, LabelEdit,
    Merge, Merging, MutantsRuns, Opened, PullCreate, PullHead, PullMerging, Run, RunAttempt, RunCancel, RunList,
    State as Bucket,
};
use git_ports::Branch;
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::MissedMutant;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Commit, Fetch, Next, Read, Refusal, State};
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::cites::Cites;
use super::super::reply::Reply;
use super::boundary::{At, Branched, FailedJob, First, Pushed};
use super::desk::{Desk, Ending, Finished, Sent, Then, Unsettled};
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause as Escalation, Detail, Line, Place, Target, Title, UnreadStep};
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
struct Body(Cites);

#[derive(Debug)]
struct Opening<'ground> {
    desk: Desk<'ground>,
    checkout: Place,
    branched: Branched,
}

#[derive(Debug)]
struct Watched<'ground> {
    desk: Desk<'ground>,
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
#[state(to = Then<Titling<'ground>>, by = Citing::cited)]
pub(super) struct Citing<'ground> {
    #[asks]
    compare: Compare,
    opening: Opening<'ground>,
}

#[derive(State, Debug)]
#[state(to = Then<Creating<'ground>>, by = Titling::titled)]
pub(super) struct Titling<'ground> {
    #[asks]
    spec: Read,
    opening: Opening<'ground>,
    body: Body,
    detail: Detail,
}

#[derive(State, Debug)]
#[state(to = Then<Numbering<'ground>>, by = Creating::created)]
pub(super) struct Creating<'ground> {
    #[asks]
    create: PullCreate,
    opening: Opening<'ground>,
}

#[derive(State, Debug)]
#[state(to = Then<Checking<'ground>>, by = Numbering::found)]
pub(super) struct Numbering<'ground> {
    #[asks]
    pull: BranchPull,
    opening: Opening<'ground>,
}

#[derive(State, Debug)]
#[state(to = Merged<'ground>, by = Checking::merged)]
pub(super) struct Checking<'ground> {
    #[asks]
    asks: (Fetch<FailedBefore>, PullMerging),
    watched: Watched<'ground>,
}

#[derive(Next, Debug)]
pub(super) enum Merged<'ground> {
    Finished(Finished),
    Lacking(Lacking<'ground>),
    Gating(Gating<'ground>),
}

#[derive(State, Debug)]
#[state(to = Concluded<'ground>, by = Lacking::lacked)]
pub(super) struct Lacking<'ground> {
    #[asks]
    compare: Compare,
    watched: Watched<'ground>,
}

#[derive(Next, Debug)]
pub(super) enum Gated<'ground> {
    Polling(Polling<'ground>),
    Superseding(Superseding<'ground>),
}

#[derive(State, Debug)]
#[state(to = Cancelled<'ground>, by = Superseding::listed)]
pub(super) struct Superseding<'ground> {
    #[asks]
    runs: MutantsRuns,
    watched: Watched<'ground>,
}

#[derive(Next, Debug)]
pub(super) enum Cancelled<'ground> {
    Unlabelling(Unlabelling<'ground>),
    Cancelling(Cancelling<'ground>),
}

#[derive(State, Debug)]
#[state(to = Cancelled<'ground>, by = Cancelling::cancelled)]
pub(super) struct Cancelling<'ground> {
    #[asks]
    cancel: RunCancel,
    rest: Vec<RunCancel>,
    watched: Watched<'ground>,
}

#[derive(State, Debug)]
#[state(to = Gated<'ground>, by = Gating::gated)]
pub(super) struct Gating<'ground> {
    #[asks]
    checks: ChecksList,
    watched: Watched<'ground>,
}

#[derive(State, Debug)]
#[state(to = Labelling<'ground>, by = Unlabelling::unlabelled)]
pub(super) struct Unlabelling<'ground> {
    #[asks]
    edit: LabelEdit,
    watched: Watched<'ground>,
}

#[derive(State, Debug)]
#[state(to = Then<Polling<'ground>>, by = Labelling::labelled)]
pub(super) struct Labelling<'ground> {
    #[asks]
    edit: LabelEdit,
    watched: Watched<'ground>,
}

#[derive(Next, Debug)]
pub(super) enum Polled<'ground> {
    Finished(Finished),
    Watching(Watching<'ground>),
    Holding(Holding<'ground>),
}

#[derive(State, Debug)]
#[state(to = Held<'ground>, by = Holding::held)]
pub(super) struct Holding<'ground> {
    #[asks]
    head: PullHead,
    watched: Watched<'ground>,
    verdict: Verdict,
}

#[derive(Next, Debug)]
pub(super) enum Held<'ground> {
    Finished(Finished),
    Judged(Judged<'ground>),
}

#[derive(State, Debug)]
#[state(to = Polled<'ground>, by = Polling::polled)]
pub(super) struct Polling<'ground> {
    #[asks]
    checks: ChecksList,
    watched: Watched<'ground>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(to = Pausing<'ground>, by = Watching::waited)]
pub(super) struct Watching<'ground> {
    #[asks]
    watch: ChecksWatch,
    watched: Watched<'ground>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(to = Then<Polling<'ground>>, by = Pausing::paused)]
pub(super) struct Pausing<'ground> {
    #[asks]
    pause: Pause,
    watched: Watched<'ground>,
    deadline: Deadline,
}

#[derive(Next, Debug)]
pub(super) enum Judged<'ground> {
    Concluded(Concluded<'ground>),
    Running(Running<'ground>),
}

#[derive(State, Debug)]
#[state(to = Attempts<'ground>, by = Running::ran)]
pub(super) struct Running<'ground> {
    #[asks]
    runs: RunList,
    watched: Watched<'ground>,
    failing: Failing,
}

#[derive(Next, Debug)]
pub(super) enum Attempts<'ground> {
    Finished(Finished),
    Attempting(Attempting<'ground>),
    Concluded(Concluded<'ground>),
}

#[derive(State, Debug)]
#[state(to = Attempts<'ground>, by = Attempting::attempted)]
pub(super) struct Attempting<'ground> {
    #[asks]
    attempt: RunAttempt,
    rest: Vec<RunAttempt>,
    watched: Watched<'ground>,
    failing: Failing,
}

#[derive(Next, Debug)]
pub(super) enum Concluded<'ground> {
    Finished(Finished),
    Logging(Logging<'ground>),
}

#[derive(State, Debug)]
#[state(to = Concluded<'ground>, by = Logging::logged)]
pub(super) struct Logging<'ground> {
    #[asks]
    log: JobLog,
    jobs: Vec<FailedJob>,
    excerpts: Vec<Excerpt>,
    watched: Watched<'ground>,
    failing: Option<Failing>,
}

impl<'ground> Citing<'ground> {
    pub(super) fn began(desk: Desk<'ground>, checkout: Place, branched: Branched) -> Citing<'ground> {
        let compare = Compare::Ahead { head: branched.head(), directory: checkout.inner().clone() };
        Citing { compare, opening: Opening { desk, checkout, branched } }
    }

    fn cited(self, compared: Result<Compared, Unanswered<JsonFailure>>) -> Then<Titling<'ground>> {
        let opening = self.opening;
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
            Err(step) => Then::Finished(opening.unread(step)),
        }
    }
}

impl<'ground> Titling<'ground> {
    fn titled(self, read: Result<Text, Refusal>) -> Then<Creating<'ground>> {
        let Titling { opening, body, detail, .. } = self;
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
            None => Then::Finished(opening.unread(UnreadStep::Detail)),
        }
    }
}

impl Opening<'_> {
    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(&At::Branch(self.branched.clone())), Escalation::Unread(step), Vec::new())
    }
}

impl<'ground> Creating<'ground> {
    fn created(self, created: Option<Ran>) -> Then<Numbering<'ground>> {
        let opening = self.opening;
        match created.and_then(Ran::printed) {
            Some(_printed) => {
                let pull = BranchPull {
                    branch: opening.branched.branch().clone(),
                    directory: opening.checkout.inner().clone(),
                };
                Then::Next(Numbering { pull, opening })
            }
            None => Then::Finished(opening.unread(UnreadStep::Open)),
        }
    }
}

impl<'ground> Numbering<'ground> {
    fn found(self, answered: Result<Opened, Unanswered<JsonFailure>>) -> Then<Checking<'ground>> {
        let opening = self.opening;
        match answered {
            Ok(opened) => {
                let Opening { desk, checkout, branched } = opening;
                let pushed = Pushed::new(Opened::pull(opened), branched.head());
                let passed = vec![Target::from(&pushed), Target::from(&branched)];
                Then::Next(Checking::began(desk, checkout, branched.branch().clone(), pushed, passed))
            }
            Err(_unread) => Then::Finished(opening.unread(UnreadStep::Open)),
        }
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

    fn labelled(&self, edit: Labelled) -> LabelEdit {
        let (pull, label, directory) = (self.pushed.pull(), Verdict::GATE.to_owned(), self.checkout.inner().clone());
        match edit {
            Labelled::Added => LabelEdit::Added { pull, label, directory },
            Labelled::Removed => LabelEdit::Removed { pull, label, directory },
        }
    }

    fn cancelling(self, cancels: &[RunCancel]) -> Cancelled<'ground> {
        match cancels.split_first() {
            Some((cancel, rest)) => {
                Cancelled::Cancelling(Cancelling { cancel: cancel.clone(), rest: rest.to_vec(), watched: self })
            }
            None => Cancelled::Unlabelling(Unlabelling { edit: self.labelled(Labelled::Removed), watched: self }),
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
        let failed = |failing: Option<Failing>| failing.into_iter().map(Commit::of);
        match ending {
            Ending::Stop => {
                let reported =
                    self.desk.agent.map(|agent| Commit::of(Reported::new(self.pushed.pull(), agent.clone())));
                let commits = reported.into_iter().chain(failed(failing)).collect();
                Concluded::Finished(self.desk.cleared(&self.passed, commits))
            }
            Ending::MergeMain { lacking } => {
                let reason = Shown::said(Stalled { pushed: self.pushed, lacking });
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
            let reason = Shown::said(Logged { pushed: self.pushed, jobs: excerpts });
            Concluded::Finished(Desk::finished(
                Ok(Reply::Block { reason }),
                failing.into_iter().map(Commit::of).collect(),
            ))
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
        Checking {
            asks: (failed, merging),
            watched: Watched { desk, checkout, branch, pushed, passed, before: Vec::new() },
        }
    }

    fn merged(
        self,
        (failed, merging): (Result<Vec<CheckName>, Refusal>, Result<Merging, Unanswered<JsonFailure>>),
    ) -> Merged<'ground> {
        let before = failed.ignoring(Ignored::Unremembered).unwrap_or_default();
        let watched = Watched { before, ..self.watched };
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
}

impl<'ground> Lacking<'ground> {
    fn lacked(self, compared: Result<Compared, Unanswered<JsonFailure>>) -> Concluded<'ground> {
        let lacking = compared
            .ignoring(Ignored::Unlacked)
            .map_or_default(|read| read.messages().iter().map(|message| First::from(message).title()).collect());
        self.watched.concluded(Ending::MergeMain { lacking }, None)
    }
}

impl<'ground> Gating<'ground> {
    fn gated(self, listed: Result<Vec<Check>, Unanswered<JsonFailure>>) -> Gated<'ground> {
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

impl<'ground> Superseding<'ground> {
    fn listed(self, listed: Result<Vec<gh_ports::Running>, Unanswered<JsonFailure>>) -> Cancelled<'ground> {
        let watched = self.watched;
        let runs = listed.ignoring(Ignored::Unsuperseded).unwrap_or_default();
        let cancels: Vec<RunCancel> =
            runs.iter().filter_map(|run| run.superseded(watched.pushed.head(), watched.checkout.inner())).collect();
        watched.cancelling(&cancels)
    }
}

impl<'ground> Cancelling<'ground> {
    fn cancelled(self, _cancelled: Option<Ran>) -> Cancelled<'ground> {
        self.watched.cancelling(&self.rest)
    }
}

impl<'ground> Unlabelling<'ground> {
    fn unlabelled(self, _unlabelled: Option<Ran>) -> Labelling<'ground> {
        Labelling { edit: self.watched.labelled(Labelled::Added), watched: self.watched }
    }
}

impl<'ground> Labelling<'ground> {
    fn labelled(self, labelled: Option<Ran>) -> Then<Polling<'ground>> {
        match labelled.and_then(Ran::printed) {
            Some(_printed) => Then::Next(self.watched.polling()),
            None => Then::Finished(self.watched.unread(UnreadStep::Label)),
        }
    }
}

impl<'ground> Polling<'ground> {
    fn polled(self, listed: Result<Vec<Check>, Unanswered<JsonFailure>>) -> Polled<'ground> {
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
            Err(step) => Polled::Finished(watched.unread(step)),
        }
    }
}

impl<'ground> Holding<'ground> {
    fn held(self, viewed: Result<Head, Unanswered<JsonFailure>>) -> Held<'ground> {
        let Holding { watched, verdict, .. } = self;
        match viewed.map(Head::head) {
            Ok(held) if held == watched.pushed.head() => Held::Judged(watched.judged(verdict)),
            Ok(moved) => Held::Finished(Sent::ended(&At::Pull(watched.pushed), Unsettled::Unheld(Some(moved)))),
            Err(_unread) => Held::Finished(watched.unread(UnreadStep::Head)),
        }
    }
}

impl<'ground> Watching<'ground> {
    fn waited(self, _watched: Option<Ran>) -> Pausing<'ground> {
        Pausing { pause: Watched::POLL, watched: self.watched, deadline: self.deadline }
    }
}

impl<'ground> Pausing<'ground> {
    fn paused(self, now: Wall) -> Then<Polling<'ground>> {
        let Pausing { watched, deadline, .. } = self;
        match deadline.due(now) {
            Due::Pending => Then::Next(Polling { checks: watched.listed(), watched, deadline }),
            Due::Passed => Then::Finished(watched.unread(UnreadStep::Overdue)),
        }
    }
}

impl<'ground> Running<'ground> {
    fn ran(self, listed: Result<Vec<Run>, Unanswered<JsonFailure>>) -> Attempts<'ground> {
        let Running { watched, failing, .. } = self;
        match listed {
            Ok(runs) => {
                let attempts: Vec<RunAttempt> =
                    runs.iter().flat_map(|run| run.earlier(watched.checkout.inner())).collect();
                watched.attempts(&attempts, failing)
            }
            Err(_unread) => Attempts::Finished(watched.unread(UnreadStep::Runs)),
        }
    }
}

impl<'ground> Attempting<'ground> {
    fn attempted(self, attempted: Result<Attempted, Unanswered<JsonFailure>>) -> Attempts<'ground> {
        let Attempting { rest, watched, failing, .. } = self;
        match attempted.map(Attempted::gated) {
            Ok(Some(gate)) => {
                Attempts::Concluded(watched.concluded(Ending::Escalate(Escalation::GatedRerun(gate)), Some(failing)))
            }
            Ok(None) => watched.attempts(&rest, failing),
            Err(_unread) => Attempts::Finished(watched.unread(UnreadStep::Attempt)),
        }
    }
}

impl<'ground> Logging<'ground> {
    fn logged(self, ran: Option<Ran>) -> Concluded<'ground> {
        let Logging { jobs, excerpts, watched, failing, .. } = self;
        let log = ran.and_then(Ran::printed).unwrap_or_else(|| Printed::new(Watched::UNLOGGED.to_owned()));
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
        write!(formatter, "{}\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)", self.0)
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
