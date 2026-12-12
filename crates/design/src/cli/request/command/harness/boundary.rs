use console_ports::Shown;
use file_ports::{Bytes, Naming, Size, Stamp};
use grammar::Grammar;
use grammar::notice::TaskFile;
use invariants::Ignoring;
use machine::{Aged, Tail};
use pipeline::Measure;
use std::collections::BTreeSet;
use timer_ports::{Elapsed, Timeout};
use transcript_ports::{Body, TaskId, Turn};

use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    Live,
    Stalled,
    Overrun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    Tasks,
    Reconciler,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Runner {
    Shell,
    Agent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Finished,
    Live,
    Hung,
    Gone,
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

    fn read(path: &Place) -> Option<Written> {
        let extension = path.named(Naming::Extension)?.shown();
        (extension.read() == Self::OUTPUT)
            .then_some(Written::Output)
            .or_else(|| (extension.read() == Self::TRANSCRIPT).then_some(Written::Transcript))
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

    fn spawned(path: &Place) -> Option<Runner> {
        let whole = path.named(Naming::Whole).map(|named| named.shown());
        let named = whole.and_then(|shown| shown.read().bytes().next());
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

    fn ending(self, said: &Shown) -> Option<Ended> {
        let text: &str = said.read();
        match self {
            Runner::Shell => Task::TRAILERS.iter().any(|trailer| text.contains(trailer)).then_some(Ended),
            Runner::Agent => (Turn::from(text) == Turn::Ended).then_some(Ended),
        }
    }

    fn status(self, ending: Option<Ended>, aged: Aged) -> Status {
        let stamped = |stamp: Stamp| {
            aged.made(|born, touched| match stamp {
                Stamp::Born => born,
                Stamp::Touched => touched,
            })
        };
        let within = |stamp: Stamp, limit: Timeout| stamped(stamp) < Elapsed::from(limit);
        let open = || {
            (within(Stamp::from(self), Task::QUIET) || within(Stamp::Touched, Task::QUIET))
                .then_some(Status::Live)
                .or_else(|| within(Stamp::Touched, Task::GONE).then_some(Status::Hung))
                .unwrap_or(Status::Gone)
        };
        let grown = self == Runner::Agent && within(Stamp::Touched, Task::QUIET);
        match ending {
            Some(Ended) if !grown => Status::Finished,
            Some(Ended) | None => open(),
        }
    }
}

impl Output {
    pub fn listed(path: &Place) -> Option<Output> {
        let runner = Runner::spawned(path)?;
        let stem = path.named(Naming::Stem)?.shown();
        let name = Body::try_new(stem.read().to_owned()).ignoring(Ignored::Untasked)?;
        Some(Output { runner, path: path.clone(), name })
    }

    pub fn tail(&self) -> Tail {
        Tail(self.path.file(), self.runner.tail(), Task::GONE)
    }
}

impl From<Runner> for Stamp {
    fn from(runner: Runner) -> Stamp {
        match runner {
            Runner::Shell => Stamp::Born,
            Runner::Agent => Stamp::Touched,
        }
    }
}

impl Task {
    const TRAILERS: [&'static str; 2] = ["[exited with code", "[killed]"];
    const QUIET: Timeout = Timeout::new(20 * 60);
    const GONE: Timeout = Timeout::new(60 * 60);
    const CONTINUATION: u8 = 0b1100_0000;
    const FOLLOWER: u8 = 0b1000_0000;

    pub fn new(Output { runner, name, .. }: Output, tail: &Bytes, aged: Aged) -> Option<Task> {
        let whole: Vec<u8> =
            tail.read().iter().copied().skip_while(|byte| byte & Self::CONTINUATION == Self::FOLLOWER).collect();
        let text = Shown::said(String::from_utf8(whole).ignoring(Ignored::Untasked)?);
        Some(Task { runner, status: runner.status(runner.ending(&text), aged), name })
    }
}

impl Stopped {
    fn holding(&self, name: &Body) -> Option<Ended> {
        let file = TaskFile::read(name.read())?;
        file.ids()
            .into_iter()
            .flatten()
            .find_map(|id| self.0.iter().find(|task| AsRef::<str>::as_ref(*task) == id))
            .map(|_stopped| Ended)
    }
}

impl From<Vec<TaskId>> for Stopped {
    fn from(tasks: Vec<TaskId>) -> Stopped {
        Stopped(tasks.into_iter().collect())
    }
}

impl Halt {
    pub fn watched(self, watch: Watch) -> Halt {
        match (self, watch) {
            (Halt::Stalled, Watch::Reconciler) => Halt::Live,
            (halt, Watch::Tasks | Watch::Reconciler) => halt,
        }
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
            (Status::Finished | Status::Gone, _) => Tasks::default(),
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
        Some(running).filter(|held| *held != Count::new(0)).map_or(Halt::Stalled, |_running| Halt::Live)
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held BTreeSet<Body>) -> Held) -> Held {
        built(&self.hung)
    }
}
