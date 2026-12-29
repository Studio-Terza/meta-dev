use std::fmt;
use std::marker::PhantomData;

use console_ports::{Answer, Shown};
use port_core::Snapshot;

use super::failure::Failure;
use crate::Outcome;

#[derive(Debug)]
pub enum Said {}

#[derive(Debug)]
pub enum Settled {}

#[derive(Debug)]
pub struct Uttered<State = Said> {
    shown: Shown,
    ended: Result<Outcome, Failure>,
    state: PhantomData<State>,
}

impl Uttered<Said> {
    pub(crate) fn new(shown: Shown, ended: Result<Outcome, Failure>) -> Uttered<Said> {
        Uttered { shown, ended, state: PhantomData }
    }

    pub(crate) fn silent(ended: Result<Outcome, Failure>) -> Uttered<Said> {
        Uttered::new(Shown::default(), ended)
    }

    pub(crate) fn settled(self, _counted: Snapshot) -> Uttered<Settled> {
        Uttered { shown: self.shown, ended: self.ended, state: PhantomData }
    }
}

impl Uttered<Settled> {
    #[must_use]
    pub fn answered(self) -> Answer {
        Answer::reported(self.ended).showing(self.shown.read())
    }
}

impl<State> fmt::Display for Uttered<State> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ended = self.ended.as_ref().map_err(ToString::to_string);
        write!(formatter, "{}{ended:?}", self.shown.read())
    }
}
