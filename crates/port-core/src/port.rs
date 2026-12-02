use super::held::{Held, Ledger, Release};
use super::op::{Op, OpName, Pass};
use super::run::Run;

#[derive(Debug)]
pub struct Meter<'run>(&'run Run);

pub trait Metered {
    fn meter(&self) -> Meter<'_>;
}

#[derive(Debug)]
pub struct Port<'run, F> {
    filler: F,
    run: &'run Run,
}

impl Meter<'_> {
    fn count(&self, name: OpName) {
        self.0.count(name);
    }
}

impl<F> Metered for Port<'_, F> {
    fn meter(&self) -> Meter<'_> {
        Meter(self.run)
    }
}

impl Run {
    pub fn port<F>(&self, filler: F) -> Port<'_, F> {
        Port { filler, run: self }
    }
}

impl<F> Port<'_, F> {
    pub fn counted_call<O: Op, T>(&self, body: impl FnOnce(&F, Pass<'_, O>) -> T) -> T {
        self.meter().count(O::NAME);
        body(&self.filler, Pass::minted())
    }

    pub fn counted_acquire<'held, O: Op, T: Holds>(
        &'held self,
        ledger: &'held Ledger<<T::Resource as Release>::Failure>,
        body: impl FnOnce(&F, Pass<'_, O>) -> T,
    ) -> T::Held<'held> {
        self.meter().count(O::NAME);
        body(&self.filler, Pass::minted()).held(Acquired { run: self.run, ledger })
    }
}

#[derive(Debug)]
pub struct Acquired<'held, R: Release> {
    run: &'held Run,
    ledger: &'held Ledger<R::Failure>,
}

pub trait Holds {
    type Resource: Release;
    type Held<'held>;

    fn held(self, acquired: Acquired<'_, Self::Resource>) -> Self::Held<'_>;
}

impl<R: Release> Holds for R {
    type Resource = R;
    type Held<'held> = Held<'held, R>;

    fn held(self, acquired: Acquired<'_, R>) -> Held<'_, R> {
        Held::acquired(self, acquired.run, acquired.ledger)
    }
}

impl<R: Release> Holds for Option<R> {
    type Resource = R;
    type Held<'held> = Option<Held<'held, R>>;

    fn held(self, acquired: Acquired<'_, R>) -> Option<Held<'_, R>> {
        self.map(|resource| Held::acquired(resource, acquired.run, acquired.ledger))
    }
}

impl<R: Release, E> Holds for Result<R, E> {
    type Resource = R;
    type Held<'held> = Result<Held<'held, R>, E>;

    fn held(self, acquired: Acquired<'_, R>) -> Result<Held<'_, R>, E> {
        self.map(|resource| Held::acquired(resource, acquired.run, acquired.ledger))
    }
}
