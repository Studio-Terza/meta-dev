use timer_ports::Wall;

use crate::asked::{Answered, Asked, Request};

pub trait State: Sized {
    type Asks: Request;
    type Next: Driven;

    fn asks(&self) -> Self::Asks;

    fn next(self, answer: <Self::Asks as Request>::Answer) -> Self::Next;
}

pub trait Driven: Sized {
    type Ended;

    fn driven<A: Answerer>(self, tape: Tape<A>) -> Played<Self::Ended>;
}

pub trait Answerer: Sized {
    fn answered(self, asked: &Asked, now: Wall) -> Heard<Self>;
}

#[derive(Debug)]
pub struct Heard<A> {
    pub answered: Option<Answered>,
    pub rest: A,
}

#[derive(Debug)]
pub struct Tape<A> {
    now: Wall,
    answers: A,
    asked: Vec<Asked>,
}

#[derive(Debug)]
pub struct Played<E> {
    pub asked: Vec<Asked>,
    pub ended: Option<E>,
}

#[derive(Debug)]
pub struct Ended<O>(pub O);

#[derive(Debug)]
pub enum Step<S: Driven<Ended = O>, O> {
    Next(S),
    Ended(Ended<O>),
}

impl<S: Driven<Ended = O>, O> Driven for Step<S, O> {
    type Ended = O;

    fn driven<A: Answerer>(self, tape: Tape<A>) -> Played<O> {
        match self {
            Step::Next(next) => Driven::driven(next, tape),
            Step::Ended(next) => Driven::driven(next, tape),
        }
    }
}

impl<A: Answerer> Tape<A> {
    #[must_use]
    pub fn new(start: Wall, answers: A) -> Tape<A> {
        Tape { now: start, answers, asked: Vec::new() }
    }

    pub fn made<Held>(&self, built: impl FnOnce(Wall) -> Held) -> Held {
        built(self.now)
    }

    fn played<S: State>(self, state: S) -> Played<<S::Next as Driven>::Ended> {
        let Tape { now, answers, asked: before } = self;
        let asks = state.asks();
        match asks.asked(now) {
            Asked::All(each) if each.is_empty() => {
                state.next(asks.heard(&Answered::idle(), now)).driven(Tape { now, answers, asked: before })
            }
            asking => {
                let Heard { answered, rest } = answers.answered(&asking, now);
                let asked = before.into_iter().chain([asking]).collect();
                match answered {
                    Some(first) => {
                        let later = now.after(first.took());
                        state.next(asks.heard(&first, later)).driven(Tape { now: later, answers: rest, asked })
                    }
                    None => Played { asked, ended: None },
                }
            }
        }
    }
}

impl Answerer for &[Answered] {
    fn answered(self, _: &Asked, _: Wall) -> Heard<Self> {
        match self.split_first() {
            Some((first, rest)) => Heard { answered: Some(first.clone()), rest },
            None => Heard { answered: None, rest: self },
        }
    }
}

impl<E> Played<E> {
    pub fn map<O>(self, mapping: impl FnOnce(E) -> O) -> Played<O> {
        Played { asked: self.asked, ended: self.ended.map(mapping) }
    }
}

impl<S: State> Driven for S {
    type Ended = <S::Next as Driven>::Ended;

    fn driven<A: Answerer>(self, tape: Tape<A>) -> Played<Self::Ended> {
        tape.played(self)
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

    fn driven<A: Answerer>(self, tape: Tape<A>) -> Played<D::Ended> {
        (*self.0).driven(tape)
    }
}

impl<O> Driven for Ended<O> {
    type Ended = O;

    fn driven<A: Answerer>(self, tape: Tape<A>) -> Played<O> {
        Played { asked: tape.asked, ended: Some(self.0) }
    }
}
