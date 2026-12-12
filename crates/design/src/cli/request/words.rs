use std::error::Error;

use console_ports::Shown;
use json_ports::{Encode, Json};
use newtype::{Deserialize, Display, Newtype, Serialize};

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

#[derive(strum::IntoStaticStr, Clone, Copy, Debug)]
enum Unencoded {
    #[strum(serialize = "{\"unencoded\":\"this line's value could not be rendered as JSON\"}")]
    Line,
}

impl Reason {
    pub fn of(failure: &impl Error) -> Reason {
        Reason(failure.to_string())
    }
}

impl Encoded {
    pub fn told<'value, E: Encode + 'value>(told: &Shown, values: impl IntoIterator<Item = &'value E>) -> Shown {
        Shown::said(format!("{}\n{}", told.read(), Encoded::lines(values).read()))
    }

    pub fn lines<'value, E: Encode + 'value>(values: impl IntoIterator<Item = &'value E>) -> Shown {
        let encoded = values.into_iter().map(|value| match Json::Compact.written(value) {
            Ok(line) => line,
            Err(_unencoded) => <&'static str>::from(Unencoded::Line).to_owned(),
        });
        Shown::said(encoded.collect::<Vec<String>>().join("\n"))
    }
}
