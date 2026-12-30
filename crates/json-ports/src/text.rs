use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use crate::provenance::{Foreign, Provenance};
use crate::{Decode, Format, Grammar};

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Text(String);

impl Text {
    #[must_use]
    pub fn new(text: String) -> Text {
        Text(text)
    }

    pub fn parsed<Held: Grammar>(&self) -> Result<Held, Held::Err> {
        self.0.parse()
    }

    pub fn decoded<Spelled: Format, Held: Decode>(&self) -> Result<Held, Spelled::Failure> {
        Spelled::read(&self.0)
    }
}

impl Provenance for Text {
    type Origin = Foreign;
}

impl fmt::Display for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for Text {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Text, Infallible> {
        Ok(Text(text.to_owned()))
    }
}
