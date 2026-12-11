use std::error::Error;

use console_ports::Shown;
use grammar::shell::{Plain, Reach, Unreadable};
use invariants::Ignoring;
use json_ports::{Encode, Grammar, Json};
use newtype::{Deserialize, Display, Newtype, Serialize};

use super::ignored::Ignored;

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLine(String);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Sha(String);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Job(String);

#[derive(Newtype, Display, Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Line(String);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Reason(String);

#[derive(Clone, Copy, Debug)]
pub struct Encoded;

impl Reason {
    pub fn of(failure: &impl Error) -> Reason {
        Reason(failure.to_string())
    }
}

impl ShellLine {
    pub fn plain(&self, reach: Reach) -> Result<Plain, Unreadable> {
        Plain::read(&self.0, reach)
    }
}

impl Line {
    #[must_use]
    pub fn reads<'read, Read: Grammar<'read>>(&'read self) -> Option<Read> {
        Read::read(&self.0)
    }
}

impl Encoded {
    pub fn told<'value, E: Encode + 'value>(told: &Shown, values: impl IntoIterator<Item = &'value E>) -> Shown {
        Shown::said(format!("{}\n{}", told.read(), Encoded::lines(values).read()))
    }

    pub fn lines<'value, E: Encode + 'value>(values: impl IntoIterator<Item = &'value E>) -> Shown {
        let encoded = values.into_iter().filter_map(|value| Json::Compact.written(value).ignoring(Ignored::Unencoded));
        Shown::said(encoded.collect::<Vec<String>>().join("\n"))
    }
}
