pub trait Edge<I> {
    type Next;

    fn take(self, input: I) -> Self::Next;
}

pub trait Keyed<S, K> {
    fn taken(&mut self, key: &K) -> Option<S>;
}

pub trait State {
    type Next;

    fn next(self) -> Self::Next;
}

pub trait Driven {
    fn driven(self);
}

pub struct Absent;

impl<C, K> Keyed<Absent, K> for C {
    fn taken(&mut self, _: &K) -> Option<Absent> {
        Some(Absent)
    }
}
