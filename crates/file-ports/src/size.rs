pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Size(u64);
}

impl Size {
    #[must_use]
    pub fn new(size: u64) -> Size {
        Size(size)
    }

    #[must_use]
    pub fn inner(&self) -> &u64 {
        &self.0
    }
}
