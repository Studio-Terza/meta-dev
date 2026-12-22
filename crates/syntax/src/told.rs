#[derive(newtype_derive::Measure, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Told(usize);

impl Told {
    pub(crate) fn line() -> Told {
        Told(1)
    }

    pub(crate) fn any(self) -> Option<Told> {
        Some(self).filter(|told| told.0 > 0)
    }
}
