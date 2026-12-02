use std::fmt;
use std::iter;
use std::path::Path;

use design_messages::{CheckName, CommitSha, PullNumber};
use dispatch_ports::{Command, Ran, Unanswered};
use gh_ports::{
    Attempted, BranchPull, Check, ChecksList, ChecksWatch, Compare, Compared, Found, Head, JobId, JobLog, LabelEdit,
    Listed, Merge, Merging, MutantsRuns, Opened, PullCreate, PullHead, PullList, PullMerging, RemoteHead, Run,
    RunCancel, RunList, Running, State,
};
use invariants::Ignoring;
use json_ports::JsonFailure;
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::super::crew::{Asked, Cut, Tape};
use super::boundary::{At, Branched, FailedJob, First, Pushed};
use crate::cli::request::Detail;
use crate::cli::request::UnreadStep;
use crate::cli::request::ignored::Ignored;
use git_ports::Branch;

#[derive(Clone, Copy, Debug)]
pub struct Hub<'hook> {
    checkout: &'hook Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Green,
    Red(Vec<FailedJob>),
}

#[derive(Debug)]
pub struct Tip {
    branch: Branch,
    head: Option<CommitSha>,
}

#[derive(Clone, Copy, Debug)]
struct Body<'spec>(&'spec Detail);

impl<'hook> Hub<'hook> {
    const QUICK: Timeout = Timeout::new(60);
    const WATCH: Timeout = Timeout::new(20 * 60);
    const POLL: Pause = Pause::new(10);
    const UNLOGGED: &'static str = "(the log could not be read)";
    const GATE: &'static str = "mutants";
    const PLAN: &'static str = "mutants-plan";

    pub fn new(checkout: &'hook Path) -> Hub<'hook> {
        Hub { checkout }
    }

    fn spoke<Spoken: Command>(
        &self,
        tape: &Tape<'_>,
        command: &Spoken,
        timeout: Timeout,
    ) -> Result<Spoken::Answer, Asked> {
        tape.spoke(command, self.checkout, timeout)
    }

    pub fn read<Spoken, Read, Failed>(
        &self,
        tape: &Tape<'_>,
        command: &Spoken,
        failed: Failed,
    ) -> Result<Read, Cut<Failed>>
    where
        Spoken: Command<Answer = Result<Read, Unanswered<JsonFailure>>>,
    {
        self.spoke(tape, command, Self::QUICK)?.map_err(|_unread| Cut::Failed(failed))
    }

    pub fn landed(&self, tape: &Tape<'_>) -> Result<Option<Vec<Listed>>, Asked> {
        Ok(Cut::settled(self.read(tape, &PullList, UnreadStep::Landed))?.ignoring(Ignored::Undrained))
    }

    pub fn cited(&self, tape: &Tape<'_>, branched: &Branched) -> Result<Detail, Cut<UnreadStep>> {
        let first = self.first(tape, branched.head())?;
        first.spec().cloned().ok_or(Cut::Failed(UnreadStep::Spec))
    }

    pub fn opened(
        &self,
        tape: &Tape<'_>,
        branched: &Branched,
        spec: &Detail,
        title: &str,
    ) -> Result<Pushed, Cut<UnreadStep>> {
        let branch = branched.branch().clone();
        let unopened = UnreadStep::Open;
        let created = PullCreate { branch: branch.clone(), title: title.to_owned(), body: Body(spec).to_string() };
        self.spoke(tape, &created, Self::QUICK)?.as_ref().and_then(Ran::succeeded).ok_or(Cut::Failed(unopened))?;
        let opened = self.read(tape, &BranchPull { branch }, unopened)?;
        Ok(Pushed::new(Opened::pull(opened), branched.head()))
    }

    fn first(&self, tape: &Tape<'_>, head: CommitSha) -> Result<First, Cut<UnreadStep>> {
        let unread = UnreadStep::Commits;
        let messages = Compared::messages(self.read(tape, &Compare::Ahead { head }, unread)?);
        messages.into_iter().next().map(First::from).ok_or(Cut::Failed(unread))
    }

    pub fn tip(&self, tape: &Tape<'_>, at: &At) -> Result<Tip, Cut<UnreadStep>> {
        match at {
            At::Pull(pushed) => {
                let viewed = self.read(tape, &PullHead { pull: pushed.pull() }, UnreadStep::Head)?;
                Ok(Tip { branch: Head::branch(&viewed).clone(), head: Some(viewed.head()) })
            }
            At::Branch(branched) => {
                let remote = RemoteHead { branch: branched.branch().clone() };
                let head = Found::head(self.read(tape, &remote, UnreadStep::Remote)?);
                Ok(Tip { branch: branched.branch().clone(), head })
            }
        }
    }

    pub fn mergeable(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Merge, Cut<UnreadStep>> {
        self.read(tape, &PullMerging { pull }, UnreadStep::Mergeable).map(Merging::merge)
    }

    pub fn lacking(&self, tape: &Tape<'_>, head: CommitSha) -> Result<Vec<String>, Asked> {
        let read = Cut::settled(self.read(tape, &Compare::Behind { head }, UnreadStep::Lacking))?;
        Ok(read.ignoring(Ignored::Unlacked).map_or_default(|compared| {
            compared.messages().into_iter().map(|message| First::from(message).title()).collect()
        }))
    }

    pub fn settled(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Verdict, Cut<UnreadStep>> {
        let deadline = Deadline::after(tape.now(), Self::WATCH);
        iter::repeat_with(|| tape.now())
            .take_while(|now| deadline.due(*now) == Due::Pending)
            .find_map(|_now| {
                let polled = self.polled(tape, pull);
                let waited = polled.and_then(|verdict| {
                    verdict.map_or_else(|| self.waited(tape, pull).map(|_woke| None), |found| Ok(Some(found)))
                });
                waited.transpose()
            })
            .unwrap_or(Err(Cut::Failed(UnreadStep::Overdue)))
    }

    fn polled(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Option<Verdict>, Cut<UnreadStep>> {
        let listed = self.listed(tape, pull)?;
        listed.map_or(Ok(None), |checks| Verdict::read(&checks)).map_err(Cut::Failed)
    }

    fn waited(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Wall, Cut<UnreadStep>> {
        self.spoke(tape, &ChecksWatch { pull }, Self::WATCH)?;
        Ok(tape.paused(Self::POLL)?)
    }

    pub fn held(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<CommitSha, Cut<UnreadStep>> {
        self.read(tape, &PullHead { pull }, UnreadStep::Head).map(Head::head)
    }

    pub fn requested(&self, tape: &Tape<'_>, pushed: Pushed, branch: &Branch) -> Result<PullNumber, Cut<UnreadStep>> {
        let pull = pushed.pull();
        let listed = self.listed(tape, pull)?.unwrap_or_default();
        let added = Hub::started(&listed).is_some() || {
            self.superseded(tape, branch, pushed.head())?;
            self.spoke(tape, &LabelEdit::Removed { pull, label: Self::GATE.to_owned() }, Self::QUICK)?;
            let labelled = self.spoke(tape, &LabelEdit::Added { pull, label: Self::GATE.to_owned() }, Self::QUICK)?;
            labelled.as_ref().and_then(Ran::succeeded).is_some()
        };
        added.then_some(pull).ok_or(Cut::Failed(UnreadStep::Label))
    }

    fn superseded(&self, tape: &Tape<'_>, branch: &Branch, head: CommitSha) -> Result<Vec<RunCancel>, Asked> {
        let listed = self.spoke(tape, &MutantsRuns { branch: branch.clone() }, Self::QUICK)?;
        let runs = listed.ignoring(Ignored::Unsuperseded).unwrap_or_default();
        runs.iter()
            .filter_map(|run: &Running| run.superseded(head))
            .map(|cancel| self.spoke(tape, &cancel, Self::QUICK).map(|_ran| cancel))
            .collect()
    }

    fn listed(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Option<Vec<Check>>, Asked> {
        Ok(self.spoke(tape, &ChecksList { pull }, Self::QUICK)?.ignoring(Ignored::Unlisted))
    }

    pub fn gated(&self, tape: &Tape<'_>, head: CommitSha) -> Result<Option<CheckName>, Cut<UnreadStep>> {
        let runs = self.read(tape, &RunList { commit: head }, UnreadStep::Runs)?;
        runs.iter()
            .flat_map(Run::earlier)
            .map(|attempt| self.read(tape, &attempt, UnreadStep::Attempt).map(Attempted::gated))
            .find_map(Result::transpose)
            .transpose()
    }

    pub fn log(&self, tape: &Tape<'_>, job: JobId) -> Result<String, Asked> {
        let ran = self.spoke(tape, &JobLog { job }, Self::QUICK)?;
        Ok(ran.as_ref().and_then(Ran::succeeded).map_or_else(|| Self::UNLOGGED.to_owned(), ToString::to_string))
    }

    fn gate(checks: &[Check]) -> Option<&Check> {
        checks.iter().find(|check| check.name().to_string() == Hub::GATE)
    }

    fn started(checks: &[Check]) -> Option<&CheckName> {
        checks
            .iter()
            .filter_map(Check::started)
            .find(|name| [Hub::PLAN, Hub::GATE].contains(&name.to_string().as_str()))
    }
}

impl Verdict {
    fn read(checks: &[Check]) -> Result<Option<Verdict>, UnreadStep> {
        let failed = checks
            .iter()
            .filter(|check| check.state() == State::Failed)
            .map(|check| check.job().map(|job| FailedJob::new(check.name().clone(), job)))
            .collect::<Option<Vec<FailedJob>>>()
            .ok_or(UnreadStep::Checks)?;
        let settled = Hub::gate(checks).is_some() && checks.iter().all(|check| check.state() == State::Passed);
        Ok(match failed.first() {
            Some(_first) => Some(Verdict::Red(failed)),
            None => settled.then_some(Verdict::Green),
        })
    }

    pub fn failed(self) -> Vec<FailedJob> {
        match self {
            Verdict::Green => Vec::new(),
            Verdict::Red(jobs) => jobs,
        }
    }
}

impl Tip {
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    pub fn head(&self) -> Option<CommitSha> {
        self.head
    }
}

impl fmt::Display for Body<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "spec: {}\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)", self.0)
    }
}
