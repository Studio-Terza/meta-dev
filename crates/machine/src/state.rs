use derive::Next;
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

    fn driven(self, tape: Tape<'_>) -> Played<Self::Ended>;
}

#[derive(Debug)]
pub struct Tape<'heard> {
    now: Wall,
    heard: &'heard [Answered],
    asked: Vec<Asked>,
}

#[derive(Debug)]
pub struct Played<E> {
    pub asked: Vec<Asked>,
    pub ended: Option<E>,
}

#[derive(Debug)]
pub struct Ended<O>(pub O);

#[derive(Next, Debug)]
pub enum Step<S: Driven<Ended = O>, O> {
    Next(S),
    Ended(Ended<O>),
}

impl<'heard> Tape<'heard> {
    #[must_use]
    pub fn new(start: Wall, heard: &'heard [Answered]) -> Tape<'heard> {
        Tape { now: start, heard, asked: Vec::new() }
    }

    #[must_use]
    pub fn now(&self) -> Wall {
        self.now
    }

    fn played<S: State>(self, state: S) -> Played<<S::Next as Driven>::Ended> {
        let Tape { now, heard, asked: before } = self;
        let asks = state.asks();
        match (asks.asked(now), heard.split_first()) {
            (Asked::All(each), _first) if each.is_empty() => {
                state.next(asks.heard(&Answered::idle(), now)).driven(Tape { now, heard, asked: before })
            }
            (asking, Some((first, rest))) => {
                let later = now.after(first.took());
                let asked = before.into_iter().chain([asking]).collect();
                state.next(asks.heard(first, later)).driven(Tape { now: later, heard: rest, asked })
            }
            (asking, None) => Played { asked: before.into_iter().chain([asking]).collect(), ended: None },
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

    fn driven(self, tape: Tape<'_>) -> Played<Self::Ended> {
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

    fn driven(self, tape: Tape<'_>) -> Played<D::Ended> {
        (*self.0).driven(tape)
    }
}

impl<O> Driven for Ended<O> {
    type Ended = O;

    fn driven(self, tape: Tape<'_>) -> Played<O> {
        Played { asked: tape.asked, ended: Some(self.0) }
    }
}
