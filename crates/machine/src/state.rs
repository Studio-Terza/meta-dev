use timer_ports::Wall;

use crate::asked::{Answered, Asked, Request};

pub trait Asking: Sized {
    type Asks: Request;

    fn asks(&self) -> Self::Asks;
}

pub trait State: Asking {
    type Next: Driven;

    fn next(self, answer: <Self::Asks as Request>::Answer) -> Self::Next;
}

pub trait Driven: Sized {
    type Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Result<Self::Ended, Exhausted>;
}

pub trait Answerer {
    fn answered(&self, asked: &Asked, now: Wall) -> Result<Answered, Exhausted>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("no answer is recorded for the call it made next")]
pub struct Exhausted;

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

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Result<O, Exhausted> {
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

    fn played<S: State>(self, state: S) -> Result<<S::Next as Driven>::Ended, Exhausted> {
        let Tape { now, answers } = self;
        let asks = state.asks();
        let first = match asks.asked(now) {
            Asked::All(each) if each.is_empty() => Answered::idle(),
            asking => answers.answered(&asking, now)?,
        };
        let later = now.after(first.took());
        state.next(asks.heard(&first, later)).driven(Tape { now: later, answers })
    }
}

impl<S: State> Driven for S {
    type Ended = <S::Next as Driven>::Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Result<Self::Ended, Exhausted> {
        tape.played(self)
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

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Result<D::Ended, Exhausted> {
        (*self.0).driven(tape)
    }
}

impl<O> Driven for Ended<O> {
    type Ended = O;

    fn driven<A: Answerer>(self, _tape: Tape<'_, A>) -> Result<O, Exhausted> {
        Ok(self.0)
    }
}
