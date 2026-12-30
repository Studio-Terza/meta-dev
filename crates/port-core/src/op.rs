use std::marker::PhantomData;

use file_ports::Text;
use newtype_derive::Display;

#[derive(Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OpName(Text);

impl OpName {
    #[must_use]
    pub fn of<Named: Op>() -> OpName {
        OpName(Text::new(Named::NAME.to_owned()))
    }
}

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
