use newtype::Newtype;

use super::held::{Held, Release};
use super::op::{Ask, OpName, Pass, Serve};
use super::run::Run;

#[derive(Debug)]
pub struct Port<'run, F> {
    filler: F,
    run: &'run Run,
}

impl Run {
    pub fn port<F>(&self, filler: F) -> Port<'_, F> {
        Port { filler, run: self }
    }
}

impl<'run, F> Port<'run, F> {
    pub fn ask<A: Ask>(&self, asked: A) -> A::Answer
    where
        F: Serve<A>,
    {
        self.run.count(OpName::new(A::NAME));
        self.filler.served(Pass::minted(), asked)
    }

    pub fn acquire<A: Ask>(&self, asked: A) -> <A::Answer as Holds>::Held<'run>
    where
        F: Serve<A>,
        A::Answer: Holds,
    {
        self.ask(asked).held(Acquired(self.run))
    }
}

#[derive(Debug)]
pub struct Acquired<'run>(&'run Run);

pub trait Holds {
    type Held<'run>;

    fn held(self, acquired: Acquired<'_>) -> Self::Held<'_>;
}

impl<R: Release> Holds for R {
    type Held<'run> = Held<'run, R>;

    fn held(self, acquired: Acquired<'_>) -> Self::Held<'_> {
        Held::acquired(self, acquired.0)
    }
}

impl<R: Release> Holds for Option<R> {
    type Held<'run> = Option<Held<'run, R>>;

    fn held(self, acquired: Acquired<'_>) -> Self::Held<'_> {
        self.map(|resource| Held::acquired(resource, acquired.0))
    }
}

impl<R: Release, E> Holds for Result<R, E> {
    type Held<'run> = Result<Held<'run, R>, E>;

    fn held(self, acquired: Acquired<'_>) -> Self::Held<'_> {
        self.map(|resource| Held::acquired(resource, acquired.0))
    }
}
