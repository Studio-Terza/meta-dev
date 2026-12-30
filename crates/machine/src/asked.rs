use std::fmt;
use std::string::FromUtf8Error;

use console_ports::Shown;
use dispatch_ports::{Call, Output, Ran};
use file_ports::{Bytes, Kind, Location, Root, Size, Text};
use newtype::Newtype;
use newtype_derive::{Display, Newtype};
use timer_ports::{Due, Elapsed, Pause, Timeout, Wall};

use crate::state::{Answerer, Exhausted};

pub trait Request {
    type Answer;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Self::Answer, Exhausted>;
}

pub trait Called {
    type Answer;

    fn call(&self) -> Call;

    fn read(ran: Result<Ran, Refusal>, began: Wall, ended: Wall) -> Self::Answer;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tailed {
    bytes: Bytes,
    quiet: Elapsed,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Reason(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Program(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Word(String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(Reason),
    #[error("nothing was recorded")]
    Unrecorded,
    #[error("it does not exist")]
    Missing,
    #[error("another holder has the lock")]
    Taken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Say(Shown);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(Vec<R>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFrom(Location, Size);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail(Location, Size, Timeout);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List(Root);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(Location, Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Append(Location, Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlock(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawn {
    program: Program,
    arguments: Vec<Word>,
    directory: Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawned {
    ran: Ran,
    began: Wall,
    ended: Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Passed,
    Failed,
}

impl Tailed {
    pub(crate) fn new(bytes: Bytes, quiet: Elapsed) -> Tailed {
        Tailed { bytes, quiet }
    }

    pub fn text(&self) -> Result<Text, FromUtf8Error> {
        self.bytes.clone().from_a_whole_letter().text()
    }

    #[must_use]
    pub fn due(&self, limit: Timeout) -> Due {
        if self.quiet < Elapsed::from(limit) { Due::Pending } else { Due::Passed }
    }
}

impl Spawned {
    #[must_use]
    pub fn exit(&self) -> Exit {
        match self.ran {
            Ran::Succeeded(_) => Exit::Passed,
            Ran::Failed(..) | Ran::Overdue => Exit::Failed,
        }
    }

    #[must_use]
    pub fn spent(&self, since: Option<Wall>) -> Option<Elapsed> {
        let began = since.unwrap_or(self.began);
        (began <= self.ended).then(|| self.ended.since(began))
    }
}

impl Say {
    #[must_use]
    pub fn new(line: Shown) -> Say {
        Say(line)
    }
}

impl<R> Fanned<R> {
    #[must_use]
    pub fn new(requests: Vec<R>) -> Fanned<R> {
        Fanned(requests)
    }
}

impl Read {
    #[must_use]
    pub fn new(file: Location) -> Read {
        Read(file)
    }
}

impl ReadFrom {
    #[must_use]
    pub fn new(file: Location, from: Size) -> ReadFrom {
        ReadFrom(file, from)
    }
}

impl Tail {
    #[must_use]
    pub fn new(file: Location, length: Size, bound: Timeout) -> Tail {
        Tail(file, length, bound)
    }
}

impl Stat {
    #[must_use]
    pub fn new(file: Location) -> Stat {
        Stat(file)
    }
}

impl List {
    #[must_use]
    pub fn new(directory: Root) -> List {
        List(directory)
    }
}

impl Make {
    #[must_use]
    pub fn new(directory: Location) -> Make {
        Make(directory)
    }
}

impl Write {
    #[must_use]
    pub fn new(file: Location, text: Text) -> Write {
        Write(file, text)
    }
}

impl Append {
    #[must_use]
    pub fn new(file: Location, text: Text) -> Append {
        Append(file, text)
    }
}

impl fmt::Display for Write {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl fmt::Display for Append {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl Lock {
    #[must_use]
    pub fn new(file: Location) -> Lock {
        Lock(file)
    }

    #[must_use]
    pub fn unlock(&self) -> Unlock {
        Unlock(self.0.clone())
    }
}

impl Unlock {
    #[must_use]
    pub fn new(file: Location) -> Unlock {
        Unlock(file)
    }
}

impl Spawn {
    #[must_use]
    pub fn new(program: Program, arguments: Vec<Word>, directory: Location) -> Spawn {
        Spawn { program, arguments, directory }
    }
}

impl Refusal {
    #[must_use]
    pub fn said(reason: impl fmt::Display) -> Refusal {
        Refusal::Said(Reason(reason.to_string()))
    }
}

impl From<file_ports::FileFailure> for Refusal {
    fn from(failure: file_ports::FileFailure) -> Refusal {
        match failure {
            file_ports::FileFailure::Missing(_) => Refusal::Missing,
            file_ports::FileFailure::Failed(source) => Refusal::said(source),
        }
    }
}

impl From<file_ports::LockFailure> for Refusal {
    fn from(failure: file_ports::LockFailure) -> Refusal {
        match failure {
            file_ports::LockFailure::Taken => Refusal::Taken,
            file_ports::LockFailure::Failed(failed) => Refusal::from(failed),
        }
    }
}

impl From<store_ports::StoreFailure> for Refusal {
    fn from(failure: store_ports::StoreFailure) -> Refusal {
        Refusal::said(failure)
    }
}

impl Request for Pause {
    type Answer = Wall;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Wall, Exhausted> {
        *now = answers.paused(*self, *now)?;
        Ok(*now)
    }
}

impl Request for Say {
    type Answer = Wall;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Wall, Exhausted> {
        *now = answers.said(&self.0, *now)?;
        Ok(*now)
    }
}

impl<C: Called> Request for C {
    type Answer = C::Answer;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<C::Answer, Exhausted> {
        let began = *now;
        let ran = answers.ran(vec![self.call()], now)?;
        Ok(C::read(ran.into_iter().next().unwrap_or(Err(Refusal::Unrecorded)), began, *now))
    }
}

impl<C: Called> Request for Fanned<C> {
    type Answer = Vec<C::Answer>;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Vec<C::Answer>, Exhausted> {
        let began = *now;
        let ran = answers.ran(self.0.iter().map(Called::call).collect(), now)?;
        Ok(ran.into_iter().map(|one| C::read(one, began, *now)).collect())
    }
}

impl<R: Request> Request for Vec<R> {
    type Answer = Vec<R::Answer>;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Vec<R::Answer>, Exhausted> {
        self.iter().map(|request| request.answer(answers, now)).collect()
    }
}

impl<R: Request> Request for Option<R> {
    type Answer = Option<R::Answer>;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Option<R::Answer>, Exhausted> {
        self.as_ref().map(|request| request.answer(answers, now)).transpose()
    }
}

impl Request for Read {
    type Answer = Result<Text, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        let read = answers.read(&self.0)?;
        Ok(read.and_then(|bytes| bytes.text().map_err(Refusal::said)))
    }
}

impl Request for ReadFrom {
    type Answer = Result<Bytes, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.read_from(&self.0, self.1)
    }
}

impl Request for Tail {
    type Answer = Result<Tailed, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.tailed(&self.0, self.1, self.2)
    }
}

impl Request for Stat {
    type Answer = Kind;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Kind, Exhausted> {
        answers.kind(&self.0)
    }
}

impl Request for List {
    type Answer = Result<Vec<Location>, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.listed(&Location::from(&self.0))
    }
}

impl Request for Make {
    type Answer = Result<Written, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.made(&self.0)
    }
}

impl Request for Write {
    type Answer = Result<Written, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.wrote(&self.0, &self.1)
    }
}

impl Request for Append {
    type Answer = Result<Written, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.appended(&self.0, &self.1)
    }
}

impl Request for Lock {
    type Answer = Result<Written, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.locked(&self.0)
    }
}

impl Request for Unlock {
    type Answer = Result<Written, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.unlocked(&self.0)
    }
}

impl Called for Spawn {
    type Answer = Result<Spawned, Refusal>;

    fn call(&self) -> Call {
        let arguments = self.arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(self.program.0.clone(), arguments, self.directory.clone(), Timeout::new(u32::MAX));
        call.printing(Output::Inherited)
    }

    fn read(answer: Result<Ran, Refusal>, began: Wall, ended: Wall) -> Result<Spawned, Refusal> {
        answer.map(|ran| Spawned { ran, began, ended })
    }
}
