use file_ports::{Bytes, Naming, Size, Text};
use grammar::Grammar;
use grammar::notice::TaskFile;
use invariants::Ignoring;
use machine::{Aged, Tail};
use pipeline::Measure;
use std::collections::BTreeSet;
use timer_ports::{Elapsed, Timeout};
use transcript_ports::{Body, TaskId, Turn};

use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use number_ports::Count;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ended;

#[derive(Debug)]
pub struct Output {
    runner: Runner,
    path: Place,
    name: Body,
}

#[derive(Debug)]
pub struct Task {
    runner: Runner,
    status: Status,
    name: Body,
}

#[derive(Debug, Default)]
pub struct Stopped(BTreeSet<TaskId>);

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Tasks {
    shells: Count,
    agents: Count,
    hung: BTreeSet<Body>,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    #[strum(serialize = "output")]
    Output,
    #[strum(serialize = "jsonl")]
    Transcript,
}

impl Runner {
    fn spawned(path: &Place) -> Option<Runner> {
        let named = Text::told(&path.named(Naming::Whole)?);
        let extension = Text::told(&path.named(Naming::Extension)?);
        let runner = match named.as_ref().chars().next()? {
            'b' => Runner::Shell,
            'a' => Runner::Agent,
            _unnamed => return None,
        };
        match (runner, extension.as_ref().parse().ignoring(Ignored::Untasked)?) {
            (Runner::Shell, Written::Transcript) => None,
            (Runner::Shell | Runner::Agent, Written::Output) | (Runner::Agent, Written::Transcript) => Some(runner),
        }
    }

    fn tail(self) -> Size {
        Size::new(match self {
            Runner::Shell => 1 << 8,
            Runner::Agent => 1 << 20,
        })
    }

    fn ending(self, text: &Text) -> Option<Ended> {
        match self {
            Runner::Shell => Task::TRAILERS.iter().any(|trailer| text.as_ref().contains(trailer)).then_some(Ended),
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
    pub fn listed(path: &Place) -> Option<Output> {
        let runner = Runner::spawned(path)?;
        let name = Body::try_new(Text::told(&path.named(Naming::Stem)?)).ignoring(Ignored::Untasked)?;
        Some(Output { runner, path: path.clone(), name })
    }

    pub fn tail(&self) -> Tail {
        Tail(self.path.file(), self.runner.tail(), Task::GONE)
    }
}

impl Grown {
    fn of(aged: Aged) -> Grown {
        let within = |limit: Timeout| aged.touched < Elapsed::from(limit);
        match (within(Task::QUIET), within(Task::GONE)) {
            (true, true | false) => Grown::Lately,
            (false, true) => Grown::Quiet,
            (false, false) => Grown::Long,
        }
    }
}

impl Task {
    const TRAILERS: [&'static str; 2] = ["[exited with code", "[killed]"];
    const QUIET: Timeout = Timeout::new(20 * 60);
    const GONE: Timeout = Timeout::new(60 * 60);

    pub fn new(Output { runner, name, .. }: Output, tail: &Bytes, aged: Aged) -> Task {
        let ending = runner.ending(&tail.mended());
        Task { runner, status: runner.status(ending, Grown::of(aged)), name }
    }
}

impl Stopped {
    fn holding(&self, name: &Body) -> Option<Ended> {
        let file = name.said(TaskFile::read)?;
        let ids = file.ids();
        self.0.iter().any(|task| ids.contains(&Some(&Text::told(task)))).then_some(Ended)
    }
}

impl From<Vec<TaskId>> for Stopped {
    fn from(tasks: Vec<TaskId>) -> Stopped {
        Stopped(tasks.into_iter().collect())
    }
}

impl From<&Tasks> for Halt {
    fn from(tasks: &Tasks) -> Halt {
        tasks.halted()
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
    pub fn halted(&self) -> Halt {
        let running = self.shells.joined(self.agents);
        if running == Count::default() { Halt::Stalled } else { Halt::Live }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held BTreeSet<Body>) -> Held) -> Held {
        built(&self.hung)
    }
}
