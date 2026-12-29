use pipeline::Measure;
use timer_ports::{Elapsed, Wall};

use crate::asked::{Answered, Asked, Request};

pub trait State: Request + Sized {
    type Next: Driven;

    fn next(self, answer: Self::Answer) -> Self::Next;
}

pub trait Driven: Sized {
    type Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Played<Self::Ended>;
}

pub trait Answerer {
    fn answered(&self, asked: &[Asked], now: Wall) -> Result<Vec<Answered>, Exhausted>;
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

    fn played<S: State>(self, state: S) -> Played<<S::Next as Driven>::Ended> {
        let Tape { now, answers } = self;
        let asked = state.asked(now);
        let told = if asked.is_empty() { Ok(Vec::new()) } else { answers.answered(&asked, now) };
        match told {
            Ok(answered) => {
                let waits = answered.iter().filter_map(|one| match one {
                    Answered::Ran(took, _) | Answered::Waited(took) => Some(*took),
                    _ => None,
                });
                let later = now.after(Elapsed::total(waits));
                let heard = state.heard(&answered, later);
                state.next(heard).driven(Tape { now: later, answers })
            }
            Err(exhausted) => Played::Short(exhausted),
        }
    }
}

impl<S: State> Driven for S {
    type Ended = <S::Next as Driven>::Ended;

    fn driven<A: Answerer>(self, tape: Tape<'_, A>) -> Played<Self::Ended> {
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
