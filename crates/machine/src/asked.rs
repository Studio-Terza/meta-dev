use std::fmt;

use dispatch_ports::{Call, DispatchFailure, Ran};
use file_ports::{Bytes, FileFailure, Location, Root, Size, Text};
use store_ports::StoreFailure;
use timer_ports::Elapsed;

use crate::state::Answerer;

pub trait Request {
    type Answer;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer;
}

pub trait Called {
    type Answer;

    fn call(&self) -> Call;

    fn read(ran: Result<Ran, Refusal>) -> Self::Answer;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(Text),
    #[error("nothing was recorded")]
    Unrecorded,
    #[error("it does not exist")]
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(Vec<R>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Both<First, Second>(First, Option<Second>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFrom(Location, Size);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Idle(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List(Root);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(Location, Text);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written;

impl<R> Fanned<R> {
    #[must_use]
    pub fn new(requests: Vec<R>) -> Fanned<R> {
        Fanned(requests)
    }
}

impl<First, Second> Both<First, Second> {
    #[must_use]
    pub fn new(first: First, second: Option<Second>) -> Both<First, Second> {
        Both(first, second)
    }

    pub fn heard<Next>(self, hear: impl FnOnce(First, Option<Second>) -> Next) -> Next {
        hear(self.0, self.1)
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

impl Idle {
    #[must_use]
    pub fn new(file: Location) -> Idle {
        Idle(file)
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

impl fmt::Display for Write {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl Refusal {
    #[must_use]
    pub fn said(reason: impl fmt::Display) -> Refusal {
        Refusal::Said(Text::new(reason.to_string()))
    }
}

impl From<FileFailure> for Refusal {
    fn from(failure: FileFailure) -> Refusal {
        match failure {
            FileFailure::Missing(_) => Refusal::Missing,
            FileFailure::Failed(source) => Refusal::said(source),
        }
    }
}

impl From<StoreFailure> for Refusal {
    fn from(failure: StoreFailure) -> Refusal {
        Refusal::said(failure)
    }
}

impl From<DispatchFailure> for Refusal {
    fn from(failure: DispatchFailure) -> Refusal {
        match failure {
            DispatchFailure::Spawn(source) => Refusal::said(source),
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined => Refusal::said(failure),
        }
    }
}

impl<C: Called> Request for C {
    type Answer = C::Answer;

    fn answer(&self, answers: &impl Answerer) -> C::Answer {
        C::read(answers.ran(&[self.call()]).into_iter().next().unwrap_or(Err(Refusal::Unrecorded)))
    }
}

impl<C: Called> Request for Fanned<C> {
    type Answer = Vec<C::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Vec<C::Answer> {
        let calls: Vec<Call> = self.0.iter().map(Called::call).collect();
        answers.ran(&calls).into_iter().map(C::read).collect()
    }
}

impl<First: Called, Second: Called> Request for Both<First, Second> {
    type Answer = Both<First::Answer, Second::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        let Both(first, second) = self;
        let calls: Vec<Call> = [first.call()].into_iter().chain(second.as_ref().map(Called::call)).collect();
        let mut ran = answers.ran(&calls);
        let other = ran.split_off(ran.len().min(1)).into_iter().next();
        let heard = First::read(ran.into_iter().next().unwrap_or(Err(Refusal::Unrecorded)));
        Both(heard, other.map(Second::read))
    }
}

impl<R: Request> Request for Vec<R> {
    type Answer = Vec<R::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Vec<R::Answer> {
        self.iter().map(|request| request.answer(answers)).collect()
    }
}

impl<R: Request> Request for Option<R> {
    type Answer = Option<R::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Option<R::Answer> {
        self.as_ref().map(|request| request.answer(answers))
    }
}

impl Request for Read {
    type Answer = Result<Text, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        answers.read(&self.0).and_then(|bytes| bytes.text().map_err(Refusal::said))
    }
}

impl Request for ReadFrom {
    type Answer = Result<Bytes, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        answers.read_from(&self.0, self.1)
    }
}

impl Request for Idle {
    type Answer = Result<Elapsed, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        answers.idled(&self.0)
    }
}

impl Request for List {
    type Answer = Result<Vec<Location>, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        answers.listed(&Location::from(&self.0))
    }
}

impl Request for Make {
    type Answer = Result<Written, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        answers.made(&self.0)
    }
}

impl Request for Write {
    type Answer = Result<Written, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        answers.wrote(&self.0, &self.1)
    }
}
