pub trait Patch: Sized {
    type Patch;

    fn between(before: &Self, after: &Self) -> Self::Patch;

    fn act(&mut self, patch: Self::Patch);

    #[must_use]
    fn acted(mut self, patch: Self::Patch) -> Self {
        self.act(patch);
        self
    }
}

pub trait Edge<I> {
    type Next;

    fn take(self, input: I) -> Self::Next;
}

pub trait Keyed<S, K>: Sized {
    fn taken(&mut self, key: &K) -> Option<S>;

    fn placed(&mut self, key: K, state: S) -> K;

    fn apply<I>(&mut self, key: K, input: I) -> Option<K>
    where
        S: Edge<I>,
        Self: Keyed<S::Next, K>,
    {
        let held: S = <Self as Keyed<S, K>>::taken(self, &key)?;
        Some(<Self as Keyed<S::Next, K>>::placed(self, key, held.take(input)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Absent;

impl Absent {
    pub fn opened<S>(self, state: S) -> S {
        state
    }

    #[must_use]
    pub fn closed<S, I>(_: S, _: I) -> Absent {
        Absent
    }
}

impl<C, K> Keyed<Absent, K> for C {
    fn taken(&mut self, _: &K) -> Option<Absent> {
        Some(Absent)
    }

    fn placed(&mut self, key: K, _: Absent) -> K {
        key
    }
}
