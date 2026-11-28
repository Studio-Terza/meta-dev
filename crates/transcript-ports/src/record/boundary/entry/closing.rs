#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closing {
    Ends,
    Trails,
    Leaves,
}
