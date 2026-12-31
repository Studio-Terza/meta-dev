use std::fmt;

use dispatch_ports::{Call, Ran};
use file_ports::{Bytes, Location, Size, Text};
use store_ports::Value;
use timer_ports::Elapsed;

use crate::asked::{Refusal, Request, Written};
use crate::statement::Statement;

pub trait State: Request + Sized {
    type Next: Driven;

    fn next(self, answer: Self::Answer) -> Self::Next;
}

pub trait Driven: Sized {
    type Ended;

    fn driven(self, answers: &impl Answerer) -> Self::Ended;
}

pub trait Answerer: fmt::Debug {
    fn ran(&self, calls: &[Call]) -> Vec<Result<Ran, Refusal>>;

    fn read(&self, file: &Location) -> Result<Bytes, Refusal>;

    fn read_from(&self, file: &Location, from: Size) -> Result<Bytes, Refusal>;

    fn idled(&self, file: &Location) -> Result<Elapsed, Refusal>;

    fn listed(&self, directory: &Location) -> Result<Vec<Location>, Refusal>;

    fn made(&self, directory: &Location) -> Result<Written, Refusal>;

    fn wrote(&self, file: &Location, text: &Text) -> Result<Written, Refusal>;

    fn fetched(&self, statement: &Statement) -> Result<Vec<Vec<Value>>, Refusal>;

    fn committed(&self, statements: &[Statement]) -> Result<store_ports::Written, Refusal>;
}

#[derive(Debug)]
pub enum Step<S: Driven> {
    Next(S),
    Ended(S::Ended),
}

impl<S: Driven> Driven for Step<S> {
    type Ended = S::Ended;

    fn driven(self, answers: &impl Answerer) -> S::Ended {
        match self {
            Step::Next(next) => next.driven(answers),
            Step::Ended(ended) => ended,
        }
    }
}

impl<S: State> Driven for S {
    type Ended = <S::Next as Driven>::Ended;

    fn driven(self, answers: &impl Answerer) -> Self::Ended {
        let answer = self.answer(answers);
        self.next(answer).driven(answers)
    }
}

impl<Told, Failure> Driven for Result<Told, Failure> {
    type Ended = Result<Told, Failure>;

    fn driven(self, _: &impl Answerer) -> Result<Told, Failure> {
        self
    }
}

impl<Told> Driven for Option<Told> {
    type Ended = Option<Told>;

    fn driven(self, _: &impl Answerer) -> Option<Told> {
        self
    }
}
