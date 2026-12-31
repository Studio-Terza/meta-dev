use json_ports::{Decode, Format, Grammar};
use newtype_derive::Newtype;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Heard(String);

impl Heard {
    pub fn parsed<Held: Grammar>(&self) -> Result<Held, Held::Err> {
        self.0.parse()
    }

    pub fn decoded<Spelled: Format, Held: Decode>(&self) -> Result<Held, Spelled::Failure> {
        Spelled::read(&self.0)
    }
}
