pub use derive::Keyed;

pub trait Edge<I> {
    type Next;

    fn take(self, input: I) -> Self::Next;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Absent;

pub trait Holds<S, K> {
    fn taken(&mut self, key: &K) -> Option<S>;
}

pub trait Place<C, K> {
    fn placed(self, collection: &mut C, key: K) -> K;
}

pub trait Keyed: Sized {
    fn apply<S, I, K>(&mut self, key: K, input: I) -> Option<K>
    where
        Self: Holds<S, K>,
        S: Edge<I>,
        S::Next: Place<Self, K>,
    {
        let held = self.taken(&key)?;
        Some(held.take(input).placed(self, key))
    }
}

impl<C, K> Holds<Absent, K> for C {
    fn taken(&mut self, _: &K) -> Option<Absent> {
        Some(Absent)
    }
}

impl<C, K> Place<C, K> for Absent {
    fn placed(self, _: &mut C, key: K) -> K {
        key
    }
}
