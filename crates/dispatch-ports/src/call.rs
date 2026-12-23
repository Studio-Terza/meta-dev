use std::fmt::{self, Display};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use file_ports::{Location, Text};
use newtype_derive::Newtype;
use port_derive::{Ask, Op};
use timer_ports::{Deadline, Timeout, Wall};

use crate::DispatchFailure;

#[derive(Op, Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Result<Ran, DispatchFailure>)]
pub struct Call {
    program: Text,
    arguments: Vec<Text>,
    directory: Location,
    timeout: Timeout,
    fed: Option<Text>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran {
    Succeeded(Text),
    Failed(Text, Text),
    Overdue,
}

impl Call {
    #[must_use]
    pub fn new(program: Text, arguments: Vec<Text>, directory: Location, timeout: Timeout) -> Call {
        Call { program, arguments, directory, timeout, fed: None, output: Output::Captured }
    }

    #[must_use]
    pub fn fed(self, input: Text) -> Call {
        Call { fed: Some(input), ..self }
    }

    #[must_use]
    pub fn printing(self, output: Output) -> Call {
        Call { output, ..self }
    }

    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(&'held Text, &'held [Text], Option<&'held Text>) -> Held,
    ) -> Held {
        built(&self.program, &self.arguments, self.fed.as_ref())
    }

    #[must_use]
    pub fn deadline(&self, start: Wall) -> Option<Deadline> {
        match self.output {
            Output::Captured | Output::Inherited => Some(Deadline::after(start, self.timeout)),
            Output::Detached => None,
        }
    }

    pub fn shown(&self, placed: impl Fn(&Location) -> Location) -> impl Display {
        fmt::from_fn(move |shown| {
            let words = self.arguments.iter().map(|word| placed(&Location::from(word)).to_string());
            let spoken: Vec<String> = [self.program.to_string()].into_iter().chain(words).collect();
            let within = Some(placed(&self.directory)).filter(|directory| *directory != Location::default());
            let place = within.map_or_else(String::new, |directory| format!(" in {directory}"));
            let fed = self.fed.as_ref().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
            writeln!(shown, "+{} {}{place}{fed}", self.timeout, spoken.join(" "))
        })
    }
}

impl From<&Call> for Command {
    fn from(call: &Call) -> Command {
        let mut command = Command::new(call.program.as_ref());
        let input = call.fed.as_ref().map_or_else(Stdio::null, |_fed| Stdio::piped());
        let [out, err] = match call.output {
            Output::Captured => [Stdio::piped(), Stdio::piped()],
            Output::Inherited => [Stdio::inherit(), Stdio::inherit()],
            Output::Detached => [Stdio::null(), Stdio::null()],
        };
        command
            .args(call.arguments.iter().map(AsRef::as_ref))
            .current_dir(&call.directory)
            .env("PWD", call.directory.to_string())
            .stdin(input)
            .stdout(out)
            .stderr(err)
            .process_group(0);
        command
    }
}

impl Ran {
    #[must_use]
    pub fn succeeded(&self) -> Option<&Text> {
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
