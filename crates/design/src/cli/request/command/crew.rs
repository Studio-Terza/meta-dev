use std::cell::{Cell, RefCell};
use std::time::Duration;

use console_ports::{Console, Shown};
use dispatch_ports::{Call, Command, Complained, Printed, Ran, Shell};
use invariants::Ignoring;
use pipeline::Measure;
use timer_ports::{Clock, Deadline, Elapsed, Pause, Timeout, Wall};

use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use newtype::Wrapping;

#[derive(Debug)]
pub struct Crew<'ports, C: Clock, G: Shell, T: Console> {
    clock: &'ports C,
    shell: &'ports G,
    console: &'ports T,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Ran(Vec<Call>),
    Paused(Pause),
    Said(Shown),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "Recorded")]
pub struct Answer {
    took: Elapsed,
    ran: Vec<Option<Ran>>,
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Printed),
    Failed(Printed),
    Refused(Complained),
    Overdue,
    Unrun,
    Paused(Pause),
    Said,
}

#[derive(Debug)]
pub struct Tape<'heard> {
    start: Wall,
    scratch: Place,
    heard: &'heard [Answer],
    read: Cell<Count>,
    asked: RefCell<Vec<Asked>>,
}

#[derive(Debug)]
pub enum Cut<E> {
    Asked(Asked),
    Failed(E),
}

impl<'ports, C: Clock, G: Shell, T: Console> Crew<'ports, C, G, T> {
    pub fn new(clock: &'ports C, shell: &'ports G, console: &'ports T) -> Crew<'ports, C, G, T> {
        Crew { clock, shell, console }
    }

    pub fn now(&self) -> Wall {
        self.clock.now()
    }

    pub fn performed(&self, start: Wall, heard: &[Answer], asked: &Asked) -> Answer {
        let before = Tape::elapsed(start, heard);
        let (after, ran) = match asked {
            Asked::Ran(calls) => (
                self.clock.now(),
                self.shell.fanned(calls).into_iter().map(|ran| ran.ignoring(Ignored::Unrun)).collect(),
            ),
            Asked::Paused(pause) => (self.clock.paused(*pause), Vec::new()),
            Asked::Said(line) => {
                let _said = self.console.said(line.read()).ignoring(Ignored::Unsaid);
                (self.clock.now(), Vec::new())
            }
        };
        Answer { took: after.since(before), ran }
    }
}

impl<'heard> Tape<'heard> {
    pub fn new(start: Wall, scratch: Place, heard: &'heard [Answer]) -> Tape<'heard> {
        Tape { start, scratch, heard, read: Cell::new(Count::new(0)), asked: RefCell::default() }
    }

    fn elapsed(start: Wall, heard: &[Answer]) -> Wall {
        start.after(Elapsed::total(heard.iter().map(|answer| answer.took)))
    }

    pub fn now(&self) -> Wall {
        Tape::elapsed(self.start, self.heard.get(..self.read.get().into_inner()).unwrap_or_default())
    }

    pub fn scratch(&self) -> &Place {
        &self.scratch
    }

    pub fn asked(self) -> Vec<Asked> {
        self.asked.into_inner()
    }

    fn heard(&self, asked: Asked) -> Result<&Answer, Asked> {
        self.asked.borrow_mut().push(asked.clone());
        let at = self.read.get();
        let heard = self.heard.get(at.into_inner()).ok_or(asked)?;
        self.read.set(at.joined(Count::new(1)));
        Ok(heard)
    }

    pub fn spoke<Spoken: Command>(
        &self,
        command: &Spoken,
        directory: &Place,
        timeout: Timeout,
    ) -> Result<Spoken::Answer, Asked> {
        let call = command.call(directory.inner().clone(), Deadline::after(self.now(), timeout));
        Ok(Spoken::answer(self.heard(Asked::Ran(vec![call]))?.ran.first().and_then(Option::as_ref)))
    }

    pub fn fanned<Spoken: Command>(
        &self,
        commands: &[Spoken],
        directory: &Place,
        timeout: Timeout,
    ) -> Result<Vec<Spoken::Answer>, Asked> {
        let deadline = Deadline::after(self.now(), timeout);
        let calls: Vec<Call> =
            commands.iter().map(|command| command.call(directory.inner().clone(), deadline)).collect();
        let ran = match calls.first() {
            Some(_first) => self.heard(Asked::Ran(calls))?.ran.as_slice(),
            None => &[],
        };
        Ok(ran.iter().map(|answered| Spoken::answer(answered.as_ref())).collect())
    }

    pub fn paused(&self, pause: Pause) -> Result<Wall, Asked> {
        self.heard(Asked::Paused(pause))?;
        Ok(self.now())
    }

    pub fn said(&self, line: Shown) -> Result<Wall, Asked> {
        self.heard(Asked::Said(line))?;
        Ok(self.now())
    }
}

impl<E> Cut<E> {
    pub fn settled<T>(cut: Result<T, Cut<E>>) -> Result<Result<T, E>, Asked> {
        match cut {
            Ok(done) => Ok(Ok(done)),
            Err(Cut::Failed(failed)) => Ok(Err(failed)),
            Err(Cut::Asked(asked)) => Err(asked),
        }
    }
}

impl<E> From<Asked> for Cut<E> {
    fn from(asked: Asked) -> Cut<E> {
        Cut::Asked(asked)
    }
}

impl From<Recorded> for Answer {
    fn from(recorded: Recorded) -> Answer {
        let ran = |ran: Option<Ran>| Answer { took: Elapsed::default(), ran: vec![ran] };
        match recorded {
            Recorded::Succeeded(printed) => ran(Some(Ran::Succeeded(printed))),
            Recorded::Failed(printed) => ran(Some(Ran::Failed(printed, Complained::default()))),
            Recorded::Refused(complained) => ran(Some(Ran::Failed(Printed::default(), complained))),
            Recorded::Overdue => ran(Some(Ran::Overdue)),
            Recorded::Unrun => ran(None),
            Recorded::Paused(pause) => Answer { took: Elapsed::from(Duration::from(pause)), ran: Vec::new() },
            Recorded::Said => Answer { took: Elapsed::default(), ran: Vec::new() },
        }
    }
}
