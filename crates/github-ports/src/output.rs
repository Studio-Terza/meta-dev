use std::fmt;
use std::str::FromStr;

use newtype_derive::Arbitrary;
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

#[derive(Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[A-Za-z_][A-Za-z0-9_-]{0,12}")]
pub struct OutputName(String);

#[derive(Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[^\n]{0,24}")]
pub struct OutputValue(String);

#[derive(Arbitrary, Protocol, Clone, Debug, PartialEq, Eq)]
#[newtype(from = StepOutput::new)]
#[protocol(name = "github-actions")]
pub struct StepOutput {
    name: OutputName,
    value: OutputValue,
}

impl FromStr for OutputName {
    type Err = Unassignable;

    fn from_str(text: &str) -> Result<OutputName, Unassignable> {
        let named = text.chars().enumerate().all(|(at, letter)| {
            letter.is_ascii_alphabetic() || letter == '_' || (at > 0 && (letter.is_ascii_digit() || letter == '-'))
        });
        (named && !text.is_empty()).then(|| OutputName(text.to_owned())).ok_or(Unassignable::Name)
    }
}

impl FromStr for OutputValue {
    type Err = Unassignable;

    fn from_str(text: &str) -> Result<OutputValue, Unassignable> {
        OutputValue::showing(&text)
    }
}

impl OutputValue {
    pub fn showing(value: &impl fmt::Display) -> Result<OutputValue, Unassignable> {
        Some(value.to_string()).filter(|shown| !shown.contains('\n')).map(OutputValue).ok_or(Unassignable::Value)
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
        Ok(StepOutput { name: name.parse()?, value: value.parse()? })
    }
}

impl fmt::Display for StepOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}={}", self.name.0, self.value.0)
    }
}
