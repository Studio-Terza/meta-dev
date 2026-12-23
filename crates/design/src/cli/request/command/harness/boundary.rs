use std::collections::BTreeSet;

use file_ports::{Bytes, Naming, Size, Text};
use grammar::Grammar;
use grammar::notice::{Exited, Runner, TaskFile};
use invariants::Ignoring;
use machine::{Aged, Tail};
use number_ports::Count;
use pipeline::Measure;
use timer_ports::{Due, Timeout};
use toml_derive::Configured;
use transcript_ports::{Body, TaskId, Turn};

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Format, Place};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    Live,
    Stalled,
    Overrun,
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

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("tasks.toml")]
pub struct Patience {
    quiet: Timeout,
    gone: Timeout,
    tail: Tails,
}

#[derive(serde::Deserialize, Clone, Copy, Debug)]
struct Tails {
    shell: Size,
    agent: Size,
}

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

impl Patience {
    pub fn tail(&self, output: &Output) -> Tail {
        let length = match output.runner {
            Runner::Shell => self.tail.shell,
            Runner::Agent => self.tail.agent,
        };
        Tail(output.path.file(), length, self.gone)
    }

    pub fn judged(&self, Output { runner, name, .. }: Output, tail: &Bytes, aged: Aged) -> Task {
        let ending = Ended::read(runner, &tail.mended());
        Task { runner, status: Status::of(runner, ending, self.grown(aged)), name }
    }

    fn grown(&self, aged: Aged) -> Grown {
        match (Due::within(aged.touched, self.quiet), Due::within(aged.touched, self.gone)) {
            (Due::Pending, _) => Grown::Lately,
            (Due::Passed, Due::Pending) => Grown::Quiet,
            (Due::Passed, Due::Passed) => Grown::Long,
        }
    }
}

impl Ended {
    fn read(runner: Runner, text: &Text) -> Option<Ended> {
        match runner {
            Runner::Shell => Exited::read(text).map(|_exited| Ended),
            Runner::Agent => (Turn::from(text) == Turn::Ended).then_some(Ended),
        }
    }
}

impl Status {
    fn of(runner: Runner, ending: Option<Ended>, grown: Grown) -> Status {
        match (runner, ending, grown) {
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
        let runner = match (Runner::read(&Text::told(&path.named(Naming::Whole)?))?, path.format()?) {
            (runner @ (Runner::Shell | Runner::Agent), Format::Output)
            | (runner @ Runner::Agent, Format::Transcript) => runner,
            (Runner::Shell, Format::Transcript) | (_, Format::Toml | Format::Markdown) => return None,
        };
        let name = Body::try_new(Text::told(&path.named(Naming::Stem)?)).ignoring(Ignored::Untasked)?;
        Some(Output { runner, path: path.clone(), name })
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
            (Status::Live, Runner::Shell) => Tasks { shells: Count::of([task]), ..Tasks::default() },
            (Status::Live, Runner::Agent) => Tasks { agents: Count::of([task]), ..Tasks::default() },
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
