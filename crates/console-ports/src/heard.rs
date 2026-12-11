use json_ports::{Decode, Json, JsonFailure};
use newtype::{Arbitrary, Newtype};

use crate::answer::Shown;

#[derive(Newtype, Arbitrary, Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard(String);

impl Heard {
    pub fn read<Read: Decode>(&self) -> Result<Read, JsonFailure> {
        Json::read(&self.0)
    }

    #[must_use]
    pub fn shown(&self) -> Shown {
        Shown::said(&self.0)
    }
}
