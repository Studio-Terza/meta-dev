use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::sync::Mutex;

use invariants::Unpoisoned;

use super::op::{Op, OpName, Pass};
use super::run::Run;

pub trait Resource: Sized {
    const NAME: OpName;
    const RELEASE: OpName;
}

pub trait Release: Resource {
    type Failure: 'static;

    fn release(&mut self, pass: Pass<'_, Released<Self>>) -> Result<ReleaseReceipt, Self::Failure>;
}

#[derive(Debug)]
pub struct Released<R>(PhantomData<R>);

impl<R: Resource> Op for Released<R> {
    const NAME: OpName = R::RELEASE;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "a release receipt proves the resource was released; hand it back to the run"]
pub struct ReleaseReceipt(OpName);

#[derive(Debug)]
pub struct Ledger<Failure>(Mutex<Vec<Failure>>);

impl<R: Resource> Pass<'_, Released<R>> {
    pub fn released(self) -> ReleaseReceipt {
        ReleaseReceipt(R::RELEASE)
    }
}

impl<Failure> Default for Ledger<Failure> {
    fn default() -> Ledger<Failure> {
        Ledger(Mutex::new(Vec::new()))
    }
}

impl<Failure> Ledger<Failure> {
    #[must_use]
    pub fn unreleased(self) -> Vec<Failure> {
        self.0.into_inner().unpoisoned()
    }

    fn recorded(&self, failure: Failure) {
        self.0.lock().unpoisoned().push(failure);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holding {
    Held,
    Released,
}

#[must_use = "a held resource is released when dropped"]
#[derive(Debug)]
pub struct Held<'held, R: Release> {
    resource: R,
    holding: Holding,
    run: &'held Run,
    ledger: &'held Ledger<R::Failure>,
}

impl<'held, R: Release> Held<'held, R> {
    pub(crate) fn acquired(resource: R, run: &'held Run, ledger: &'held Ledger<R::Failure>) -> Self {
        Held { resource, holding: Holding::Held, run, ledger }
    }

    pub fn end(mut self) -> Result<ReleaseReceipt, R::Failure> {
        match std::mem::replace(&mut self.holding, Holding::Released) {
            Holding::Held => self.run.released(&mut self.resource),
            Holding::Released => Ok(ReleaseReceipt(R::RELEASE)),
        }
    }
}

impl<R: Release> Deref for Held<'_, R> {
    type Target = R;

    fn deref(&self) -> &R {
        &self.resource
    }
}

impl<R: Release> DerefMut for Held<'_, R> {
    fn deref_mut(&mut self) -> &mut R {
        &mut self.resource
    }
}

impl Run {
    fn released<R: Release>(&self, resource: &mut R) -> Result<ReleaseReceipt, R::Failure> {
        self.count(R::RELEASE);
        resource.release(Pass::minted())
    }
}

impl<R: Release> Drop for Held<'_, R> {
    fn drop(&mut self) {
        match std::mem::replace(&mut self.holding, Holding::Released) {
            Holding::Held => match self.run.released(&mut self.resource) {
                Ok(_receipt) => (),
                Err(failure) => self.ledger.recorded(failure),
            },
            Holding::Released => (),
        }
    }
}
