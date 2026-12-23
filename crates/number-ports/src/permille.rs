use newtype::Wrapping;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

use crate::Count;

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Permille(usize);

impl Permille {
    #[must_use]
    pub fn of(part: Count, whole: Count) -> Permille {
        Permille(part.taken().saturating_mul(1000).div_ceil(whole.taken().max(1)))
    }
}
