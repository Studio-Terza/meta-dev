use design_messages::Overran;
use file_ports::{Location, Naming, Size, Text};
use grammar::Grammar;
use invariants::Ignoring;
use machine::{Refusal, Tail, Tailed};
use newtype::{Guarded, Newtype};
use pipeline::Measure;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use timer_ports::{Due, Timeout};
use transcript_ports::{Body, TaskFile, TaskId, Turn};

use crate::cli::Count;
use crate::cli::request::ignored::Ignored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    Live,
    Stalled,
    Overrun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Runner {
    Shell,
    Agent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Live,
    Hung,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grown {
    Lately,
    Quiet,
    Long,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aging {
    quiet: Timeout,
    gone: Timeout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ended;

#[derive(Debug)]
pub struct Outputs {
    aging: Aging,
    each: Vec<Output>,
}

#[derive(Debug)]
struct Output {
    runner: Runner,
    path: Location,
    name: Body,
}

#[derive(Debug)]
struct Task {
    runner: Runner,
    status: Status,
    name: Body,
}

#[derive(Debug, Default)]
pub struct Stopped(BTreeSet<TaskId>);

pipeline::measured! {
    #[derive(Debug)]
    pub struct Tasks {
        shells: Count,
        agents: Count,
        hung: BTreeSet<Body>,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    Output,
    Transcript,
}

impl Written {
    const OUTPUT: &'static str = "output";
    const TRANSCRIPT: &'static str = "jsonl";

    fn read(path: &Location) -> Option<Written> {
        let extension = path.name(Naming::Extension)?;
        (extension == Self::OUTPUT)
            .then_some(Written::Output)
            .or_else(|| (extension == Self::TRANSCRIPT).then_some(Written::Transcript))
    }

    fn kept_by(self, runner: Runner) -> Option<Runner> {
        match self {
            Written::Output => Some(runner),
            Written::Transcript => (runner == Runner::Agent).then_some(runner),
        }
    }
}

impl Runner {
    const SHELL: u8 = b'b';
    const AGENT: u8 = b'a';

    fn spawned(path: &Location) -> Option<Runner> {
        let named = path.name(Naming::Whole).map(OsStr::as_encoded_bytes).and_then(<[u8]>::first).copied();
        let runner = named.and_then(|first| {
            (first == Self::SHELL).then_some(Runner::Shell).or_else(|| (first == Self::AGENT).then_some(Runner::Agent))
        })?;
        Written::read(path)?.kept_by(runner)
    }

    fn tail(self) -> Size {
        Size::new(match self {
            Runner::Shell => 1 << 8,
            Runner::Agent => 1 << 20,
        })
    }

    fn ending(self, said: &Text) -> Option<Ended> {
        let text = said.read();
        match self {
            Runner::Shell => Task::TRAILERS.iter().any(|trailer| text.contains(trailer)).then_some(Ended),
            Runner::Agent => (Turn::from(text) == Turn::Ended).then_some(Ended),
        }
    }

    fn status(self, ending: Option<Ended>, grown: Grown) -> Status {
        match (self, ending, grown) {
            (Runner::Shell, None, Grown::Lately) | (Runner::Agent, None | Some(Ended), Grown::Lately) => Status::Live,
            (Runner::Agent, None, Grown::Quiet) => Status::Hung,
            (Runner::Shell, Some(Ended), Grown::Lately)
            | (Runner::Shell, None | Some(Ended), Grown::Quiet | Grown::Long)
            | (Runner::Agent, Some(Ended), Grown::Quiet | Grown::Long)
            | (Runner::Agent, None, Grown::Long) => Status::Done,
        }
    }
}

impl Output {
    fn listed(path: Location) -> Option<Output> {
        let runner = Runner::spawned(&path)?;
        let name = path
            .name(Naming::Stem)
            .and_then(OsStr::to_str)
            .and_then(|stem| Body::try_new(stem.to_owned()).ignoring(Ignored::Untasked))?;
        Some(Output { runner, path, name })
    }
}

impl Outputs {
    pub fn tails(&self) -> Vec<Tail> {
        let tail = |output: &Output| Tail::new(output.path.clone(), output.runner.tail(), self.aging.gone);
        self.each.iter().map(tail).collect()
    }

    pub fn tasks(self, tails: Vec<Result<Tailed, Refusal>>) -> Tasks {
        let Outputs { aging, each } = self;
        let read = each.into_iter().zip(tails);
        read.filter_map(|(output, tail)| Task::new(output, &tail.ignoring(Ignored::Untasked)?, aging)).collect()
    }
}

impl Aging {
    pub fn over(self, listed: Vec<Result<Vec<Location>, Refusal>>) -> Outputs {
        let files = listed.into_iter().flat_map(|folder| folder.ignoring(Ignored::Untasked).unwrap_or_default());
        Outputs { aging: self, each: files.filter_map(Output::listed).collect() }
    }

    fn grown(self, tailed: &Tailed) -> Grown {
        match (tailed.due(self.quiet), tailed.due(self.gone)) {
            (Due::Pending, Due::Pending | Due::Passed) => Grown::Lately,
            (Due::Passed, Due::Pending) => Grown::Quiet,
            (Due::Passed, Due::Passed) => Grown::Long,
        }
    }
}

impl Task {
    const TRAILERS: [&'static str; 2] = ["[exited with code", "[killed]"];

    fn new(Output { runner, name, .. }: Output, tailed: &Tailed, aging: Aging) -> Option<Task> {
        let text = tailed.text().ignoring(Ignored::Untasked)?;
        Some(Task { runner, status: runner.status(runner.ending(&text), aging.grown(tailed)), name })
    }
}

impl Stopped {
    fn holding(&self, name: &Body) -> Option<Ended> {
        TaskFile::read(name.read())?.stopped(&self.0).map(|_stopped| Ended)
    }
}

impl From<Vec<TaskId>> for Stopped {
    fn from(tasks: Vec<TaskId>) -> Stopped {
        Stopped(tasks.into_iter().collect())
    }
}

impl From<&Tasks> for Halt {
    fn from(tasks: &Tasks) -> Halt {
        match (tasks.hung.first(), tasks.shells.joined(tasks.agents) == Count::default()) {
            (Some(_hung), _) => Halt::Overrun,
            (None, true) => Halt::Stalled,
            (None, false) => Halt::Live,
        }
    }
}

impl FromIterator<Task> for Tasks {
    fn from_iter<Read: IntoIterator<Item = Task>>(tasks: Read) -> Tasks {
        Tasks::total(tasks.into_iter().map(Tasks::from))
    }
}

impl From<Task> for Tasks {
    fn from(task: Task) -> Tasks {
        match (task.status, task.runner) {
            (Status::Live, Runner::Shell) => Tasks { shells: Count::new(1), ..Tasks::default() },
            (Status::Live, Runner::Agent) => Tasks { agents: Count::new(1), ..Tasks::default() },
            (Status::Hung, _) => Tasks { hung: BTreeSet::from([task.name]), ..Tasks::default() },
            (Status::Done, _) => Tasks::default(),
        }
    }
}

impl Tasks {
    #[must_use]
    pub fn unstopped(self, stopped: &Stopped) -> Tasks {
        Tasks { hung: self.hung.into_iter().filter(|name| stopped.holding(name).is_none()).collect(), ..self }
    }

    #[must_use]
    pub fn unreported(self, reported: &[Body]) -> Tasks {
        Tasks { hung: self.hung.into_iter().filter(|name| !reported.contains(name)).collect(), ..self }
    }
}

impl Tasks {
    pub fn overran(self) -> Overran {
        self.hung.into_iter().collect()
    }
}
