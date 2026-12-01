use pipeline::Measure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Measure)]
pub(crate) struct Told(usize);

impl Told {
    pub(crate) fn line() -> Told {
        Told(1)
    }
}
