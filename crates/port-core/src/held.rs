use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

use invariants::Ignoring;
use newtype::Newtype;

use super::ignored::Ignored;
use super::op::{Op, OpName, Pass};
use super::run::Run;

pub trait Resource: Sized {
    const NAME: &'static str;
    const RELEASE: &'static str;
}

pub trait Release: Resource {
    type Failure;

    fn release(&mut self, pass: Pass<'_, Released<Self>>) -> Result<ReleaseReceipt, Self::Failure>;
}

#[derive(Debug)]
pub struct Released<R>(PhantomData<R>);

impl<R: Resource> Op for Released<R> {
    const NAME: &'static str = R::RELEASE;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "a release receipt proves the resource was released; hand it back to the run"]
pub struct ReleaseReceipt(OpName);

impl<R: Resource> Pass<'_, Released<R>> {
    pub fn released(self) -> ReleaseReceipt {
        ReleaseReceipt(OpName::new(R::RELEASE))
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
        match std::mem::replace(&mut self.holding, Holding::Released) {
            Holding::Held => self.run.released(&mut self.resource),
            Holding::Released => Ok(ReleaseReceipt(OpName::new(R::RELEASE))),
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
        self.count(OpName::new(R::RELEASE));
        resource.release(Pass::minted())
    }
}

impl<R: Release> Drop for Held<'_, R> {
    fn drop(&mut self) {
        match std::mem::replace(&mut self.holding, Holding::Released) {
            Holding::Held => {
                let _receipt = self.run.released(&mut self.resource).ignoring(Ignored::Unreleased);
            }
            Holding::Released => (),
        }
    }
}
