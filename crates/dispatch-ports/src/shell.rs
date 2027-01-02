use std::fmt;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio};
use std::thread::{self, JoinHandle};

use file_ports::{Location, Placed};
use json_ports::{Decode, Format, Grammar, Listing};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use timer_ports::{Deadline, Timeout, Wall};

use crate::{DispatchFailure, Unanswered};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    program: String,
    arguments: Vec<String>,
    directory: Location,
    timeout: Timeout,
    fed: Option<String>,
    output: Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Captured,
    Inherited,
}

#[derive(Newtype, Display, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Printed(String);

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Complained(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran {
    Succeeded(Printed),
    Failed(Printed, Complained),
    Overdue,
}

impl Ran {
    pub fn read<Held, Unread: fmt::Display>(
        self,
        read: impl FnOnce(&Printed) -> Result<Held, Unread>,
    ) -> Result<Held, Unanswered> {
        match self {
            Ran::Succeeded(printed) => {
                read(&printed).map_err(|unread| Unanswered::Unread(Complained(unread.to_string())))
            }
            Ran::Failed(_, complained) => Err(Unanswered::Failed(complained)),
            Ran::Overdue => Err(Unanswered::Overdue),
        }
    }

    #[must_use]
    pub fn finished(self) -> Ran {
        match self {
            Ran::Succeeded(printed) | Ran::Failed(printed, _) => Ran::Succeeded(printed),
            Ran::Overdue => Ran::Overdue,
        }
    }
}

impl From<Printed> for Complained {
    fn from(printed: Printed) -> Complained {
        Complained(printed.0)
    }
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
    pub fn command(&self) -> Command {
        self.directory.place(self)
    }

    pub(crate) fn input(&self) -> Stdio {
        if self.fed.is_some() { Stdio::piped() } else { Stdio::null() }
    }

    pub(crate) fn feed(&self, mut stdin: ChildStdin) -> JoinHandle<io::Result<Printed>> {
        let input = self.fed.clone().unwrap_or_default();
        thread::spawn(move || stdin.write_all(input.as_bytes()).map(|()| Printed::default()))
    }

    pub(crate) fn failed(&self) -> impl Fn(io::Error) -> DispatchFailure {
        DispatchFailure::of(&self.program)
    }

    #[must_use]
    pub fn deadline(&self, start: Wall) -> Deadline {
        Deadline::after(start, self.timeout)
    }

    pub(crate) fn streams(&self) -> [Stdio; 2] {
        match self.output {
            Output::Captured => [Stdio::piped(), Stdio::piped()],
            Output::Inherited => [Stdio::inherit(), Stdio::inherit()],
        }
    }
}

impl Placed for &Call {
    type Found = Command;

    fn placed(self, at: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.arguments).current_dir(at).env(Call::CURRENT, at).process_group(0);
        command
    }
}

impl fmt::Display for Call {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = [self.program.clone()].into_iter().chain(self.arguments.iter().map(ToString::to_string));
        let fed = self.fed.as_ref().map_or_default(|fed| format!(" fed:\n{fed}"));
        write!(formatter, "{} in {}{fed}", words.collect::<Vec<String>>().join(" "), self.directory.display())
    }
}

impl Complained {
    pub fn listed<Held: Listing>(&self) -> Result<Vec<Held::Item>, Held::Unread> {
        Held::listed(&self.0)
    }
}

impl Printed {
    pub fn parsed<Held: Grammar>(&self) -> Result<Held, Held::Err> {
        self.0.parse()
    }

    pub fn listed<Held: Listing>(&self) -> Result<Vec<Held::Item>, Held::Unread> {
        Held::listed(&self.0)
    }

    pub fn decoded<Spelled: Format, Held: Decode>(&self) -> Result<Held, Spelled::Failure> {
        Spelled::read(&self.0)
    }
}
