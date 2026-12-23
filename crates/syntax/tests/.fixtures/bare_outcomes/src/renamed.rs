use std::convert::TryFrom as Reading;
use std::result::Result as Outcome;
use std::string::String as Text;

pub struct Told;

impl Told {
    pub fn told(&self) -> Outcome<Told, Text> { Ok(Told) }
    pub fn unit(&self) -> Outcome<(), Told> { Ok(()) }
}

impl Reading<Text> for Told {
    type Error = Told;
    fn try_from(_: Text) -> Outcome<Told, Told> { Ok(Told) }
}

impl From<bool> for Told {
    fn from(_: bool) -> Told { Told }
}
