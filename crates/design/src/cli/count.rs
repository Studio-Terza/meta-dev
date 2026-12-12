use newtype::{Arbitrary, Deserialize, Display, Newtype, Serialize, Wrapping};

pipeline::measured! {
    #[derive(Newtype, Arbitrary, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Count(usize);
}

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Permille(usize);

#[derive(Newtype, Serialize, Deserialize, Display, Clone, Debug, PartialEq, Eq)]
pub struct Sought(String);

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Axis {
    Trigger,
    Activity,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Counting {
    Tokens,
    Turns,
    Attempts,
}

impl Permille {
    const WHOLE: usize = 1000;

    #[must_use]
    pub fn of(part: Count, whole: Count) -> Permille {
        Permille((*part.inner() * Permille::WHOLE).div_ceil((*whole.inner()).max(1)))
    }
}
