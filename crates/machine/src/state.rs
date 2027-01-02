use std::fmt;

use dispatch_ports::{Call, Ran};
use file_ports::{Bytes, Location, Size, Text};
use store_ports::{StoreFailure, Value};
use timer_ports::Elapsed;

use crate::asked::{Refusal, Request, Written};
use crate::file_of::FileOf;
use crate::statement::Statement;

pub trait State: Request + Sized {
    type Failure: From<Refusal>;
    type Next: Driven<Self::Failure>;

    fn next(self, answer: Self::Answer) -> Result<Self::Next, Self::Failure>;
}

pub trait Driven<Failure>: Sized {
    type Told;

    fn driven(self, answers: &impl Answerer) -> Result<Self::Told, Failure>;
}

pub trait Answerer: fmt::Debug {
    fn ran(&self, calls: &[Call]) -> Result<Vec<Ran>, Refusal>;

    fn read(&self, file: &Location) -> Result<Bytes, Refusal>;

    fn read_from(&self, file: &Location, from: Size) -> Result<Bytes, Refusal>;

    fn idled(&self, file: &Location) -> Result<Option<Elapsed>, Refusal>;

    fn listed<Held>(&self, directory: &Location) -> Result<Vec<FileOf<Held>>, Refusal>;

    fn made(&self, directory: &Location) -> Result<Written, Refusal>;

    fn wrote(&self, file: &Location, text: &Text) -> Result<Written, Refusal>;

    fn fetched(&self, statement: &Statement) -> Result<Vec<Vec<Value>>, StoreFailure>;

    fn committed(&self, statements: &[Statement]) -> Result<store_ports::Written, Refusal>;
}

#[derive(Debug)]
pub enum Step<S, Told> {
    Next(S),
    Ended(Told),
}

#[derive(Debug)]
pub struct Ended<Told>(pub Told);

impl<Failure, S: Driven<Failure>> Driven<Failure> for Step<S, S::Told> {
    type Told = S::Told;

    fn driven(self, answers: &impl Answerer) -> Result<S::Told, Failure> {
        match self {
            Step::Next(next) => next.driven(answers),
            Step::Ended(told) => Ok(told),
        }
    }
}

impl<S: State> Driven<S::Failure> for S {
    type Told = <S::Next as Driven<S::Failure>>::Told;

    fn driven(self, answers: &impl Answerer) -> Result<Self::Told, S::Failure> {
        let answer = self.answer(answers)?;
        self.next(answer)?.driven(answers)
    }
}

impl<Failure, Told> Driven<Failure> for Ended<Told> {
    type Told = Told;

    fn driven(self, _: &impl Answerer) -> Result<Told, Failure> {
        Ok(self.0)
    }
}
