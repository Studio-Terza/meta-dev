use file_ports::Location;
use newtype_derive::{Deserialize, Display, Newtype};
use port_derive::{Ask, Op};

use timer_ports::Timeout;

use crate::DispatchFailure;

#[derive(Op, Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Result<Ran, DispatchFailure>)]
pub struct Call {
    program: String,
    arguments: Vec<String>,
    directory: Location,
    timeout: Timeout,
    fed: Option<String>,
    output: Output,
}

#[derive(Newtype, Op, Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Vec<Result<Ran, DispatchFailure>>)]
pub struct Fan(Vec<Call>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Captured,
    Inherited,
    Detached,
}

#[derive(Newtype, Display, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Printed(String);

#[derive(Newtype, Display, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Complained(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran {
    Succeeded(Printed),
    Failed(Printed, Complained),
    Overdue,
}

impl Call {
    #[must_use]
    pub fn new(program: impl Into<String>, arguments: Vec<String>, directory: Location, timeout: Timeout) -> Call {
        Call { program: program.into(), arguments, directory, timeout, fed: None, output: Output::Captured }
    }

    #[must_use]
    pub fn fed(self, input: String) -> Call {
        Call { fed: Some(input), ..self }
    }

    #[must_use]
    pub fn printing(self, output: Output) -> Call {
        Call { output, ..self }
    }

    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    pub(crate) fn output(&self) -> Output {
        self.output
    }

    #[must_use]
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    #[must_use]
    pub fn directory(&self) -> &Location {
        &self.directory
    }

    #[must_use]
    pub fn timeout(&self) -> Timeout {
        self.timeout
    }

    #[must_use]
    pub fn input(&self) -> Option<&str> {
        self.fed.as_deref()
    }
}

impl Ran {
    #[must_use]
    pub fn succeeded(&self) -> Option<&Printed> {
        match self {
            Ran::Succeeded(printed) => Some(printed),
            Ran::Failed(..) | Ran::Overdue => None,
        }
    }

    #[must_use]
    pub fn printed(self) -> Option<Printed> {
        match self {
            Ran::Succeeded(printed) => Some(printed),
            Ran::Failed(..) | Ran::Overdue => None,
        }
    }
}

impl Printed {
    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}

impl Complained {
    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}
