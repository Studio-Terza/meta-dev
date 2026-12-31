#![no_std]

pub trait Measure {
    fn joined(self, other: Self) -> Self;
}

pub struct Homely;

impl Measure for Homely {
    fn joined(self, _: Homely) -> Homely {
        self
    }
}
