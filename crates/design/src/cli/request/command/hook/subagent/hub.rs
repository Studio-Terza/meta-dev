use std::fmt;
use std::iter;
use std::path::Path;

use design_messages::{CheckName, CommitSha, PullNumber};
use dispatch_ports::{Command, Ran};
use gh_ports::{
    Attempted, Change, Check, ChecksList, ChecksWatch, Compare, Head, JobId, JobLog, LabelEdit, Listed, Merge, Merging,
    Opened, PullCreate, PullList, PullView, RemoteHead, Run, RunList, State, Unread, Viewed,
};
use git_ports::Branch;
use invariants::Ignoring;
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::super::crew::{Asked, Cut, Tape};
use super::boundary::{Branched, FailedJob, First, Pushed};
use crate::cli::request::Detail;
use crate::cli::request::UnreadStep;
use crate::cli::request::ignored::Ignored;

#[derive(Clone, Copy, Debug)]
pub struct Hub<'hook> {
    checkout: &'hook Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Green,
    Red(Vec<FailedJob>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unopened {
    Unpushed(Option<CommitSha>),
    Unread(UnreadStep),
}

#[derive(Clone, Copy, Debug)]
struct Body<'spec>(&'spec Detail);

impl<'hook> Hub<'hook> {
    const QUICK: Timeout = Timeout::new(60);
    const WATCH: Timeout = Timeout::new(20 * 60);
    const POLL: Pause = Pause::new(10);
    const UNLOGGED: &'static str = "(the log could not be read)";
    const GATE: &'static str = "mutants";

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

    fn read<Spoken, Read, Failed>(&self, tape: &Tape<'_>, command: &Spoken, failed: Failed) -> Result<Read, Cut<Failed>>
    where
        Spoken: Command<Answer = Result<Read, Unread>>,
    {
        self.spoke(tape, command, Self::QUICK)?.map_err(|_unread| Cut::Failed(failed))
    }

    pub fn viewed<Fields: Viewed, Failed>(
        &self,
        tape: &Tape<'_>,
        pull: PullNumber,
        failed: Failed,
    ) -> Result<Fields, Cut<Failed>> {
        self.read(tape, &PullView::<Fields>::numbered(pull), failed)
    }

    pub fn landed(&self, tape: &Tape<'_>) -> Result<Option<Vec<Listed>>, Asked> {
        Ok(Cut::settled(self.read(tape, &PullList, UnreadStep::Landed))?.ignoring(Ignored::Undrained))
    }

    pub fn cited(&self, tape: &Tape<'_>, branched: &Branched) -> Result<Detail, Cut<Unopened>> {
        let held =
            self.read(tape, &RemoteHead::new(branched.branch().clone()), Unopened::Unread(UnreadStep::Remote))?;
        held.filter(|pushed| *pushed == branched.head()).ok_or(Cut::Failed(Unopened::Unpushed(held)))?;
        let first = self.first(tape, branched.head())?;
        first.spec().cloned().ok_or(Cut::Failed(Unopened::Unread(UnreadStep::Spec)))
    }

    pub fn opened(
        &self,
        tape: &Tape<'_>,
        branched: &Branched,
        spec: &Detail,
        title: &str,
    ) -> Result<Pushed, Cut<Unopened>> {
        let branch: &Branch = branched.branch();
        let unopened = Unopened::Unread(UnreadStep::Open);
        let created = PullCreate::new(branch.clone(), title.to_owned(), Body(spec).to_string());
        self.spoke(tape, &created, Self::QUICK)?.as_ref().and_then(Ran::succeeded).ok_or(Cut::Failed(unopened))?;
        let opened: Opened = self.read(tape, &PullView::<Opened>::branched(branch.clone()), unopened)?;
        Ok(Pushed::new(opened.pull(), branched.head()))
    }

    fn first(&self, tape: &Tape<'_>, head: CommitSha) -> Result<First, Cut<Unopened>> {
        let unread = Unopened::Unread(UnreadStep::Commits);
        let messages = self.read(tape, &Compare::Ahead(head), unread)?.messages();
        messages.into_iter().next().map(First::from).ok_or(Cut::Failed(unread))
    }

    pub fn head(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<CommitSha, Cut<UnreadStep>> {
        self.viewed::<Head, _>(tape, pull, UnreadStep::Head).map(|read| read.head())
    }

    pub fn mergeable(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Merge, Cut<UnreadStep>> {
        self.viewed::<Merging, _>(tape, pull, UnreadStep::Mergeable).map(|read| read.merge())
    }

    pub fn lacking(&self, tape: &Tape<'_>, head: CommitSha) -> Result<Vec<String>, Asked> {
        let read = Cut::settled(self.read(tape, &Compare::Behind(head), UnreadStep::Lacking))?;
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
        self.spoke(tape, &ChecksWatch::new(pull), Self::WATCH)?;
        Ok(tape.paused(Self::POLL)?)
    }

    pub fn requested(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<PullNumber, Cut<UnreadStep>> {
        let listed = self.listed(tape, pull)?.unwrap_or_default();
        let added = Hub::gate(&listed).is_some() || {
            self.spoke(tape, &LabelEdit::new(pull, Change::Removed, Self::GATE.to_owned()), Self::QUICK)?;
            let added = LabelEdit::new(pull, Change::Added, Self::GATE.to_owned());
            let labelled = self.spoke(tape, &added, Self::QUICK)?;
            labelled.as_ref().and_then(Ran::succeeded).is_some()
        };
        added.then_some(pull).ok_or(Cut::Failed(UnreadStep::Label))
    }

    fn listed(&self, tape: &Tape<'_>, pull: PullNumber) -> Result<Option<Vec<Check>>, Asked> {
        Ok(self.spoke(tape, &ChecksList::new(pull), Self::QUICK)?.ignoring(Ignored::Unlisted))
    }

    pub fn gated(&self, tape: &Tape<'_>, head: CommitSha) -> Result<Option<CheckName>, Cut<UnreadStep>> {
        let runs = self.read(tape, &RunList::new(head), UnreadStep::Runs)?;
        runs.iter()
            .flat_map(Run::earlier)
            .map(|attempt| self.read(tape, &attempt, UnreadStep::Attempt).map(Attempted::gated))
            .find_map(Result::transpose)
            .transpose()
    }

    pub fn log(&self, tape: &Tape<'_>, job: JobId) -> Result<String, Asked> {
        let ran = self.spoke(tape, &JobLog::new(job), Self::QUICK)?;
        Ok(ran.as_ref().and_then(Ran::succeeded).map_or_else(|| Self::UNLOGGED.to_owned(), ToString::to_string))
    }

    fn gate(checks: &[Check]) -> Option<&Check> {
        checks.iter().find(|check| check.name().to_string() == Hub::GATE)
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

impl From<UnreadStep> for Unopened {
    fn from(step: UnreadStep) -> Unopened {
        Unopened::Unread(step)
    }
}

impl fmt::Display for Body<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "spec: {}\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)", self.0)
    }
}
