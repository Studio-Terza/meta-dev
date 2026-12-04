use newtype::{Arbitrary, Display, Newtype, Serialize, Wrapping};

pipeline::measured! {
    #[derive(Newtype, Arbitrary, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Count(usize);
}

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Permille(usize);

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Axis {
    Trigger,
    Value,
    Activity,
}

impl Permille {
    const WHOLE: usize = 1000;

    #[must_use]
    pub fn of(part: Count, whole: Count) -> Permille {
        Permille((part.into_inner() * Permille::WHOLE).div_ceil(whole.into_inner().max(1)))
    }
}
