use std::error::Error;

use console_ports::Shown;
use file_ports::Text;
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

#[derive(Clone, Copy, Debug)]
pub struct Encoded;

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

impl Encoded {
    pub fn told<'value, E: Encode + 'value>(told: &Shown, values: impl IntoIterator<Item = &'value E>) -> Shown {
        Shown::said(format_args!("{told}\n{}", Encoded::lines(values)))
    }

    pub fn lines<'value, E: Encode + 'value>(values: impl IntoIterator<Item = &'value E>) -> Shown {
        let encoded = values.into_iter().filter_map(|value| Json::Compact.written(value).ignoring(Ignored::Unencoded));
        Shown::said(Text::from("\n").separating(encoded))
    }
}
