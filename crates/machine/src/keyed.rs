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
    #[must_use]
    fn placed(self, key: K, state: S) -> Self;

    #[must_use]
    fn moved<I>(self, key: K, input: I) -> Self
    where
        S: Edge<I>,
        Self: Keyed<S::Next, K>;
}

pub trait Enters<Collection> {
    #[must_use]
    fn entered(self, collection: Collection) -> Collection;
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
    fn placed(self, _: K, _: Absent) -> C {
        self
    }

    fn moved<I>(self, key: K, input: I) -> C
    where
        Absent: Edge<I>,
        C: Keyed<<Absent as Edge<I>>::Next, K>,
    {
        Keyed::placed(self, key, Absent.take(input))
    }
}
