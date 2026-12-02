pub trait Edge<I> {
    type Next;

    fn take(self, input: I) -> Self::Next;
}

pub trait Holds<S, K> {
    fn taken(&mut self, key: &K) -> Option<S>;
}

pub trait Place<C, K> {
    fn placed(self, collection: &mut C, key: K) -> K;
}

pub struct Absent;

impl<C, K> Holds<Absent, K> for C {
    fn taken(&mut self, _: &K) -> Option<Absent> {
        Some(Absent)
    }
}
