pub trait Edge<I> {
    type Next;

    fn take(self, input: I) -> Self::Next;
}
