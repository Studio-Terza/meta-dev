use json_ports::{Decode, Format, Grammar};
use newtype_derive::{Arbitrary, Newtype};

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
pub struct Heard(String);

impl Heard {
    pub fn parsed<Held: Grammar>(&self) -> Result<Held, Held::Unread> {
        Held::parsed(&self.0)
    }

    pub fn decoded<Spelled: Format, Held: Decode>(&self) -> Result<Held, Spelled::Failure> {
        Spelled::decoded(&self.0)
    }
}
