use std::fmt;

use dispatch_ports::{Call, DispatchFailure, Ran, Unanswered};
use file_ports::{Bytes, FileFailure, Location, Size, Text};
use store_ports::StoreFailure;
use timer_ports::Elapsed;

use crate::state::Answerer;

pub trait Request {
    type Answer;

    fn answer(&self, answers: &impl Answerer) -> Result<Self::Answer, Refusal>;
}

pub trait Called {
    type Answer;

    fn call(&self) -> Call;

    fn read(ran: Ran) -> Result<Self::Answer, Refusal>;
}

#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(Text),
    #[error(transparent)]
    File(#[from] FileFailure),
    #[error(transparent)]
    Store(#[from] StoreFailure),
    #[error(transparent)]
    Dispatch(#[from] DispatchFailure),
    #[error(transparent)]
    Unanswered(#[from] Unanswered),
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
    const UNRUN: &'static str = "a program that was asked for was not run";

    #[must_use]
    pub fn said(reason: impl fmt::Display) -> Refusal {
        Refusal::Said(Text::new(reason.to_string()))
    }
}

impl<C: Called> Request for C {
    type Answer = C::Answer;

    fn answer(&self, answers: &impl Answerer) -> Result<C::Answer, Refusal> {
        let ran = answers.ran(&[self.call()])?.into_iter().next();
        C::read(ran.ok_or_else(|| Refusal::said(Refusal::UNRUN))?)
    }
}

impl<C: Called> Request for Fanned<C> {
    type Answer = Vec<C::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Result<Vec<C::Answer>, Refusal> {
        let calls: Vec<Call> = self.0.iter().map(Called::call).collect();
        answers.ran(&calls)?.into_iter().map(C::read).collect()
    }
}

impl<First: Called, Second: Called> Request for Both<First, Second> {
    type Answer = Both<First::Answer, Second::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Result<Self::Answer, Refusal> {
        let Both(first, second) = self;
        let calls: Vec<Call> = [first.call()].into_iter().chain(second.as_ref().map(Called::call)).collect();
        let mut ran = answers.ran(&calls)?;
        let later = second.as_ref().and_then(|_asked| ran.pop());
        let heard = First::read(ran.pop().ok_or_else(|| Refusal::said(Refusal::UNRUN))?)?;
        Ok(Both(heard, later.map(Second::read).transpose()?))
    }
}

impl<R: Request> Request for Vec<R> {
    type Answer = Vec<R::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Result<Vec<R::Answer>, Refusal> {
        self.iter().map(|request| request.answer(answers)).collect()
    }
}

impl<R: Request> Request for Option<R> {
    type Answer = Option<R::Answer>;

    fn answer(&self, answers: &impl Answerer) -> Result<Option<R::Answer>, Refusal> {
        self.as_ref().map(|request| request.answer(answers)).transpose()
    }
}

impl Request for Read {
    type Answer = Text;

    fn answer(&self, answers: &impl Answerer) -> Result<Text, Refusal> {
        let Read(file) = self;
        answers.read(file)?.text().map_err(|unread| Refusal::said(format_args!("{}: {unread}", file.display())))
    }
}

impl Request for ReadFrom {
    type Answer = Bytes;

    fn answer(&self, answers: &impl Answerer) -> Result<Bytes, Refusal> {
        answers.read_from(&self.0, self.1)
    }
}

impl Request for Idle {
    type Answer = Option<Elapsed>;

    fn answer(&self, answers: &impl Answerer) -> Result<Option<Elapsed>, Refusal> {
        answers.idled(&self.0)
    }
}

impl Request for Make {
    type Answer = Written;

    fn answer(&self, answers: &impl Answerer) -> Result<Written, Refusal> {
        answers.made(&self.0)
    }
}

impl Request for Write {
    type Answer = Written;

    fn answer(&self, answers: &impl Answerer) -> Result<Written, Refusal> {
        answers.wrote(&self.0, &self.1)
    }
}
