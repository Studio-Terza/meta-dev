use console_ports::Shown;
use grammar::shell::{Act, Reach, Unreadable};
use invariants::Ignoring;
use json_ports::{Encode, Json};
use newtype_derive::Deserialize;

use super::ignored::Ignored;

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLine(String);

#[derive(Clone, Copy, Debug)]
pub struct Encoded;

impl ShellLine {
    pub fn acts(&self, reach: Reach) -> Result<Vec<Act>, Unreadable> {
        Act::read(&self.0, reach)
    }
}

impl Encoded {
    pub fn told<'value, E: Encode + 'value>(told: &Shown, values: impl IntoIterator<Item = &'value E>) -> Shown {
        Shown::said(format!("{told}\n{}", Encoded::lines(values)))
    }

    pub fn lines<'value, E: Encode + 'value>(values: impl IntoIterator<Item = &'value E>) -> Shown {
        let encoded = values.into_iter().filter_map(|value| Json::Compact.written(value).ignoring(Ignored::Unencoded));
        Shown::said(encoded.map(|line| line.to_string()).collect::<Vec<String>>().join("\n"))
    }
}
