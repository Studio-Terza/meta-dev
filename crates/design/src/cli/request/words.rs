use std::error::Error;
use std::fmt::Display;

use console_ports::Shown;
use file_ports::{Joint, Text};
use grammar::shell::{Plain, Reach, Unreadable};
use invariants::Ignoring;
use json_ports::{Encode, Json};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

use super::ignored::Ignored;

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLine(Text);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Sha(Text);

#[derive(Newtype, Display, Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Line(Text);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Reason(Text);

#[derive(Debug)]
pub struct Encoded(Vec<Text>);

impl Reason {
    pub fn of(failure: &impl Error) -> Reason {
        Reason(Text::told(failure))
    }
}

impl ShellLine {
    pub fn plain(&self, reach: Reach) -> Result<Plain, Unreadable> {
        Plain::read(&self.0, reach)
    }
}

impl<'value, E: Encode + 'value> FromIterator<&'value E> for Encoded {
    fn from_iter<Values: IntoIterator<Item = &'value E>>(values: Values) -> Encoded {
        let encoded = values.into_iter().filter_map(|value| Json::Compact.written(value).ignoring(Ignored::Unencoded));
        Encoded(encoded.collect())
    }
}

impl Encoded {
    pub fn of<E: Encode>(value: &E) -> Encoded {
        [value].into_iter().collect()
    }

    pub fn shown(self, joint: Joint) -> Shown {
        Shown::said(joint.joining(self.0))
    }

    pub fn under(self, told: &impl Display) -> Shown {
        let headed = [Text::told(told)].into_iter().chain(self.0);
        Shown::said(Joint::Rows.joining(headed))
    }
}
