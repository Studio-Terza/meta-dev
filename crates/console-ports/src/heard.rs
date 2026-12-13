use json_ports::{Decode, Json, JsonFailure};
use newtype_derive::{Arbitrary, Display, Newtype};

#[derive(Newtype, Arbitrary, Display, Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard(String);

impl Heard {
    pub fn read<Read: Decode>(&self) -> Result<Read, JsonFailure> {
        Json::read(&self.0)
    }
}
