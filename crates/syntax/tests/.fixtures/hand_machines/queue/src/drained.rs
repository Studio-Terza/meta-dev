use machine::*;

pub struct Settled;

impl State for Settled {
    type Next = Absent;

    fn next(self) -> Absent {
        Absent
    }
}

impl machine::Driven for Absent {
    fn driven(self) {}
}
