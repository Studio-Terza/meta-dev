use std::marker::PhantomData;
use std::mem;

use invariants::Ignoring;

use super::ignored::Ignored;
use super::op::{Op, OpName, Pass};
use super::run::Run;

pub trait Resource: Sized {
    const NAME: OpName;
    const RELEASE: OpName;
}

pub trait Release: Resource {
    type Failure;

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

impl<R: Resource> Pass<'_, Released<R>> {
    pub fn released(self) -> ReleaseReceipt {
        ReleaseReceipt(R::RELEASE)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holding {
    Held,
    Released,
}

#[must_use = "a held resource is released when dropped"]
#[derive(Debug)]
pub struct Held<'run, R: Release> {
    resource: R,
    holding: Holding,
    run: &'run Run,
}

impl<'run, R: Release> Held<'run, R> {
    pub(crate) fn acquired(resource: R, run: &'run Run) -> Self {
        Held { resource, holding: Holding::Held, run }
    }

    pub fn end(mut self) -> Result<ReleaseReceipt, R::Failure> {
        match mem::replace(&mut self.holding, Holding::Released) {
            Holding::Held => self.run.released(&mut self.resource),
            Holding::Released => Ok(ReleaseReceipt(R::RELEASE)),
        }
    }

    pub fn using<Shown>(&self, work: impl FnOnce(&R) -> Shown) -> Shown {
        work(&self.resource)
    }

    pub fn changing<Shown>(&mut self, work: impl FnOnce(&mut R) -> Shown) -> Shown {
        work(&mut self.resource)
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
        match mem::replace(&mut self.holding, Holding::Released) {
            Holding::Held => {
                let _receipt = self.run.released(&mut self.resource).ignoring(Ignored::Unreleased);
            }
            Holding::Released => (),
        }
    }
}
