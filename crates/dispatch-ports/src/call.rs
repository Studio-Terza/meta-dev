use std::env::var_os;
use std::fmt::Display;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use file_ports::{Joint, Location, Text};
use newtype_derive::Newtype;
use port_derive::Ask;
use timer_ports::{Deadline, Timeout, Wall};

use crate::DispatchFailure;

#[derive(Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Result<Ran, DispatchFailure>)]
pub struct Call {
    program: Text,
    arguments: Vec<Text>,
    directory: Location,
    timeout: Timeout,
    fed: Option<Text>,
    home: Option<Location>,
    output: Output,
}

#[derive(derive_more::Display, Newtype, Debug)]
#[display("CARGO_BIN_EXE_{}", _0.program)]
pub(crate) struct Own(Call);

#[derive(Newtype, Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Vec<Result<Ran, DispatchFailure>>)]
pub struct Fan(Vec<Call>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Captured,
    Inherited,
    Detached,
}

#[derive(derive_more::Display, Debug)]
#[display("+{timeout} {words}{place}{fed}\n")]
struct Spoken {
    timeout: Timeout,
    words: Text,
    place: Aside,
    fed: Aside,
}

#[derive(derive_more::Display, Debug)]
enum Aside {
    #[display("")]
    Unsaid,
    #[display(" in {_0}")]
    Place(Location),
    #[display(" fed:\n{_0}\n")]
    Fed(Text),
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
        Call { program, arguments, directory, timeout, fed: None, home: None, output: Output::Captured }
    }

    #[must_use]
    pub fn homed(self, home: Location) -> Call {
        Call { home: Some(home), ..self }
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
        let words = self.arguments.iter().map(|word| Text::told(&placed(&Location::from(word))));
        let within = Some(placed(&self.directory)).filter(|directory| *directory != Location::default());
        Spoken {
            timeout: self.timeout,
            words: Joint::Words.joining([self.program.clone()].into_iter().chain(words)),
            place: within.map_or(Aside::Unsaid, Aside::Place),
            fed: self.fed.clone().map_or(Aside::Unsaid, Aside::Fed),
        }
    }
}

impl TryFrom<Own> for Call {
    type Error = DispatchFailure;

    fn try_from(own: Own) -> Result<Call, DispatchFailure> {
        let built = var_os(own.to_string()).map(|path| Text::told(&Location::from(path)));
        let Own(call) = own;
        match built {
            Some(program) => Ok(Call { program, ..call }),
            None => Err(DispatchFailure::Foreign(call.program)),
        }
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
            .envs(call.home.iter().map(|home| ("HOME", home.as_ref())))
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
