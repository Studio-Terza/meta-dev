use std::error::Error;

use console_ports::Shown;
use grammar::shell::{Act, Reach, Unreadable};
use invariants::Ignoring;
use json_ports::{Encode, Json};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

use super::ignored::Ignored;

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLine(String);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Sha(String);

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Line(String);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Reason(String);

#[derive(Clone, Copy, Debug)]
pub struct Encoded;

impl ShellLine {
    pub fn acts(&self, reach: Reach) -> Result<Vec<Act>, Unreadable> {
        Act::read(&self.0, reach)
    }
}

impl Reason {
    pub fn of(failure: &impl Error) -> Reason {
        Reason(failure.to_string())
    }
}

impl Encoded {
    pub fn told<'value, E: Encode + 'value>(told: &Shown, values: impl IntoIterator<Item = &'value E>) -> Shown {
        Shown::said(format!("{told}\n{}", Encoded::lines(values)))
    }

    pub fn lines<'value, E: Encode + 'value>(values: impl IntoIterator<Item = &'value E>) -> Shown {
        let encoded = values.into_iter().filter_map(|value| Json::Compact.written(value).ignoring(Ignored::Unencoded));
        Shown::said(encoded.collect::<Vec<String>>().join("\n"))
    }
}
