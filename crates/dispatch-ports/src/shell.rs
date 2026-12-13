use std::ops::Not;
use std::os::unix::process::CommandExt;
use std::process::Command;

use file_ports::Location;
use newtype_derive::{Deserialize, Display, Newtype};
use port_derive::{Ask, Op};

use timer_ports::{Deadline, Timeout, Wall};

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

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Spoken(String);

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

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held str, &'held [String]) -> Held) -> Held {
        built(&self.program, &self.arguments)
    }

    pub(crate) fn output(&self) -> Output {
        self.output
    }

    #[must_use]
    pub fn input(&self) -> Option<&str> {
        self.fed.as_deref()
    }

    pub(crate) fn commanded(&self) -> Command {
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

    #[must_use]
    pub fn shown(&self, placed: impl Fn(&Location) -> Location) -> Spoken {
        let words = self.arguments.iter().map(|word| placed(&Location::new(word.as_str())).display().to_string());
        let spoken = [self.program.clone()].into_iter().chain(words);
        let shown = placed(&self.directory);
        let within = Some(shown).filter(|directory| directory.as_os_str().is_empty().not());
        let place = within.map_or_else(String::new, |directory| format!(" in {}", directory.display()));
        let fed = self.fed.as_deref().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
        Spoken(format!("+{} {}{place}{fed}\n", self.timeout, spoken.collect::<Vec<String>>().join(" ")))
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

impl Fan {
    #[must_use]
    pub fn calls(&self) -> &[Call] {
        &self.0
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
