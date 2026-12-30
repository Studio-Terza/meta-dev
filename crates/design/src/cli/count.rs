use json_derive::Ours;
use newtype::Count;
use newtype_derive::Display;
use pipeline::Measure;

#[derive(Ours, serde::Serialize, serde::Deserialize, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct Permille(Count);

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Axis {
    Trigger,
    Activity,
}

impl Permille {
    const WHOLE: usize = 1000;

    #[must_use]
    pub fn of(part: Count, whole: Count) -> Permille {
        Permille(Count::total([part; Permille::WHOLE]).over(whole))
    }
}
