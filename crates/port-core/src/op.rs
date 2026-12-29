use std::marker::PhantomData;

use newtype_derive::{Display, Newtype};

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OpName(&'static str);

pub trait Op {
    const NAME: &'static str;
}

pub trait Ask: Op {
    type Answer;
}

pub trait Serve<A: Ask> {
    fn served(&self, pass: Pass<'_, A>, asked: A) -> A::Answer;
}

#[derive(Debug)]
pub struct Pass<'call, O> {
    call: PhantomData<fn(&'call ()) -> &'call ()>,
    op: PhantomData<O>,
}

impl<O> Pass<'_, O> {
    pub(crate) fn minted() -> Self {
        Pass { call: PhantomData, op: PhantomData }
    }
}
