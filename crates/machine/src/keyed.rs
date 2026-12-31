pub trait Edge<I> {
    type Next;

    fn take(self, input: I) -> Self::Next;
}

pub trait Keyed<S, K>: Sized {
    #[must_use]
    fn placed(self, key: K, state: S) -> Self;
}

pub trait Enters<Collection> {
    #[must_use]
    fn entered(self, collection: Collection) -> Collection;
}
