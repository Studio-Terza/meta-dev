mod drained;

use machine::{Absent, Edge as Step};

pub struct Cleared;

#[derive(machine::Edge)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub struct Derived;

pub struct Open;

impl Step<Cleared> for Open {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl machine::Keyed<Open, u8> for Vec<Open> {
    fn taken(&mut self, _: &u8) -> Option<Open> {
        self.pop()
    }
}

pub trait Keyed {
    fn held(&self) -> usize;
}

impl Keyed for Open {
    fn held(&self) -> usize {
        1
    }
}
