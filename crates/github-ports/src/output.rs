use std::fmt;
use std::str::FromStr;

use newtype::Checked;
use newtype_derive::{Arbitrary, Newtype};
use port_derive::Protocol;

#[derive(Debug, thiserror::Error)]
pub enum Unassignable {
    #[error("a step output name is a letter or underscore followed by letters, digits, underscores or dashes")]
    Name,
    #[error("a step output value is one line")]
    Value,
    #[error("a step output is one name=value line")]
    Line,
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[A-Za-z_][A-Za-z0-9_-]{0,12}")]
pub struct OutputName(String);

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[^\n]{0,24}")]
pub struct OutputValue(String);

#[derive(Arbitrary, Protocol, Clone, Debug, PartialEq, Eq)]
#[newtype(from = StepOutput::new)]
#[protocol(name = "github-actions")]
pub struct StepOutput {
    name: OutputName,
    value: OutputValue,
}

impl Checked for OutputName {
    type Error = Unassignable;

    fn checked(text: &Self::Inner) -> Result<&Self::Inner, Unassignable> {
        let named = text.chars().enumerate().all(|(at, letter)| {
            letter.is_ascii_alphabetic() || letter == '_' || (at > 0 && (letter.is_ascii_digit() || letter == '-'))
        });
        (named && !text.is_empty()).then_some(text).ok_or(Unassignable::Name)
    }
}

impl Checked for OutputValue {
    type Error = Unassignable;

    fn checked(text: &Self::Inner) -> Result<&Self::Inner, Unassignable> {
        Some(text).filter(|value| !value.contains('\n')).ok_or(Unassignable::Value)
    }
}

impl StepOutput {
    #[must_use]
    pub fn new(name: OutputName, value: OutputValue) -> StepOutput {
        StepOutput { name, value }
    }
}

impl FromStr for StepOutput {
    type Err = Unassignable;

    fn from_str(line: &str) -> Result<StepOutput, Unassignable> {
        let letters: Vec<char> = line.chars().collect();
        let name: String = letters.iter().take_while(|letter| **letter != '=').collect();
        let value: String = match letters.get(name.chars().count()..) {
            Some(['=', value @ .., '\n']) => Ok(value.iter().collect()),
            Some(_) | None => Err(Unassignable::Line),
        }?;
        Ok(StepOutput { name: OutputName::try_new(name)?, value: OutputValue::try_new(value)? })
    }
}

impl fmt::Display for StepOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}={}", self.name.0, self.value.0)
    }
}
