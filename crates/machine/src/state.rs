use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Call, Ran};
use file_ports::{Bytes, Kind, Location, Size, Text};
use store_ports::Value;
use timer_ports::{Pause, Timeout, Wall};

use crate::asked::{Refusal, Request, Tailed, Written};
use crate::statement::Statement;

pub trait State: Request + Sized {
    type Next: Driven;

    fn next(self, answer: Self::Answer) -> Self::Next;
}

pub trait Driven: Sized {
    type Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Played<Self::Ended>;
}

pub trait Answerer: fmt::Debug {
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted>;

    fn paused(&self, pause: Pause, now: Wall) -> Result<Wall, Exhausted>;

    fn said(&self, line: &Shown, now: Wall) -> Result<Wall, Exhausted>;

    fn read(&self, file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted>;

    fn read_from(&self, file: &Location, from: Size) -> Result<Result<Bytes, Refusal>, Exhausted>;

    fn tailed(&self, file: &Location, length: Size, bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted>;

    fn kind(&self, file: &Location) -> Result<Kind, Exhausted>;

    fn listed(&self, directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted>;

    fn made(&self, directory: &Location) -> Result<Result<Written, Refusal>, Exhausted>;

    fn wrote(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted>;

    fn appended(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted>;

    fn locked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted>;

    fn unlocked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted>;

    fn fetched(&self, statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted>;

    fn committed(&self, statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("no answer is recorded for the call it made next")]
pub struct Exhausted;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played<O> {
    Out(O),
    Short(Exhausted),
}

#[derive(Debug)]
pub struct Tape<'answers, A> {
    now: Wall,
    answers: &'answers A,
}

#[derive(Debug)]
pub struct Ended<O>(O);

#[derive(Debug)]
pub enum Step<S: Driven<Ended = O>, O> {
    Next(S),
    Ended(Ended<O>),
}

impl<S: Driven<Ended = O>, O> Driven for Step<S, O> {
    type Ended = O;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Played<O> {
        match self {
            Step::Next(next) => Driven::driven(next, tape),
            Step::Ended(next) => Driven::driven(next, tape),
        }
    }
}

impl<'answers, A: Answerer> Tape<'answers, A> {
    #[must_use]
    pub fn new(start: Wall, answers: &'answers A) -> Tape<'answers, A> {
        Tape { now: start, answers }
    }
}

impl<S: State> Driven for S {
    type Ended = <S::Next as Driven>::Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Played<Self::Ended> {
        let Tape { mut now, answers } = tape;
        match self.answer(answers, &mut now) {
            Ok(answer) => self.next(answer).driven(Tape { now, answers }),
            Err(exhausted) => Played::Short(exhausted),
        }
    }
}

impl<O> Ended<O> {
    #[must_use]
    pub fn new(outcome: O) -> Ended<O> {
        Ended(outcome)
    }
}

#[derive(Debug)]
pub struct Boxed<D>(Box<D>);

impl<D> Boxed<D> {
    pub fn new(driven: D) -> Boxed<D> {
        Boxed(Box::new(driven))
    }
}

impl<D: Driven> Driven for Boxed<D> {
    type Ended = D::Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Played<D::Ended> {
        (*self.0).driven(tape)
    }
}

impl<O> Driven for Ended<O> {
    type Ended = O;

    fn driven<A: Answerer>(self, _tape: Tape<'_, A>) -> Played<O> {
        Played::Out(self.0)
    }
}
