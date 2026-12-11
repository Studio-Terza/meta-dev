pub mod kind;

use kind::Validity;

pub trait Wrapping: Sized {
    type Inner;
}

pub trait Taken: Wrapping {
    fn taken(self) -> Self::Inner;
}

pub trait Newtype: Wrapping + Validity<Kind = kind::Unchecked> {
    fn new(inner: Self::Inner) -> Self;
}
