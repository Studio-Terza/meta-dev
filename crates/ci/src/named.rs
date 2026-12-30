use console_ports::Argument;
use newtype_derive::{Deserialize, Display};

use crate::budgets::Measured;
use crate::cone::Crate;

#[derive(Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(String);

impl StageName {
    const COMPILING: &'static str = "test-compile";
    const RUNNING: &'static str = "test-run";

    pub(crate) fn of(measured: Measured, name: &Crate) -> StageName {
        StageName(format!("{measured} {name}"))
    }
}

impl From<Measured> for StageName {
    fn from(measured: Measured) -> StageName {
        StageName(String::from(match measured {
            Measured::Compile => StageName::COMPILING,
            Measured::Test => StageName::RUNNING,
        }))
    }
}

impl From<&Argument> for StageName {
    fn from(argument: &Argument) -> StageName {
        StageName(argument.to_string())
    }
}
