use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use file_ports::Location;
use newtype_derive::{Deserialize, Display, Newtype};
use port_derive::{Ask, Op};
use timer_ports::{Deadline, Timeout, Wall};

use crate::system_shell::Launched;
use crate::{DispatchFailure, SystemShell};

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

#[derive(Op, Ask, Clone, Debug, PartialEq, Eq)]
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
    const CURRENT: &'static str = "PWD";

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

    #[must_use]
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    #[must_use]
    pub fn input(&self) -> Option<&str> {
        self.fed.as_deref()
    }

    #[must_use]
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.arguments)
            .current_dir(&self.directory)
            .env(Call::CURRENT, self.directory.as_os_str())
            .process_group(0);
        command
    }

    #[must_use]
    pub fn deadline(&self, start: Wall) -> Deadline {
        Deadline::after(start, self.timeout)
    }

    pub(crate) fn streams(&self) -> Option<[Stdio; 2]> {
        match self.output {
            Output::Captured => Some([Stdio::piped(), Stdio::piped()]),
            Output::Inherited => Some([Stdio::inherit(), Stdio::inherit()]),
            Output::Detached => None,
        }
    }
}

impl Fan {
    #[must_use]
    pub fn new(calls: Vec<Call>) -> Fan {
        Fan(calls)
    }

    pub(crate) fn launched(&self) -> Vec<Result<Launched, DispatchFailure>> {
        self.0.iter().map(SystemShell::launched).collect()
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
