pub(crate) mod built;

use std::fmt::Display;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use file_ports::{Joint, Location, Text};
use newtype_derive::Newtype;
use port_derive::Ask;
use timer_ports::{Deadline, Elapsed, Pause, Timeout, Wall};

use crate::DispatchFailure;

#[derive(Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Result<Ran, DispatchFailure>)]
pub struct Call {
    program: Text,
    arguments: Vec<Text>,
    directory: Location,
    lasting: Lasting,
    fed: Option<Text>,
    home: Option<Location>,
    output: Output,
}

#[derive(Newtype, Ask, Clone, Debug, PartialEq, Eq)]
#[ask(Answer = Vec<Result<Ran, DispatchFailure>>)]
pub struct Fan(Vec<Call>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Captured,
    Inherited,
}

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lasting {
    #[display("+{_0} ")]
    Within(Timeout),
    #[display("")]
    Unbounded,
    #[display("& ")]
    Detached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Awaited {
    Until(Deadline),
    Ending,
    Never,
}

#[derive(derive_more::Display, Debug)]
#[display("{lasting}{words}{place}{fed}\n")]
struct Spoken {
    lasting: Lasting,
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
    pub fn new(program: Text, arguments: Vec<Text>, directory: Location, lasting: Lasting) -> Call {
        Call { program, arguments, directory, lasting, fed: None, home: None, output: Output::Captured }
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

    pub(crate) fn awaited(&self, start: Wall) -> Awaited {
        match self.lasting {
            Lasting::Within(timeout) => Awaited::Until(Deadline::after(start, timeout)),
            Lasting::Unbounded => Awaited::Ending,
            Lasting::Detached => Awaited::Never,
        }
    }

    pub fn shown(&self, placed: impl Fn(&Location) -> Location) -> impl Display {
        let words = self.arguments.iter().map(|word| Text::told(&placed(&Location::from(word))));
        let within = Some(placed(&self.directory)).filter(|directory| *directory != Location::default());
        Spoken {
            lasting: self.lasting,
            words: Joint::Words.joining([self.program.clone()].into_iter().chain(words)),
            place: within.map_or(Aside::Unsaid, Aside::Place),
            fed: self.fed.clone().map_or(Aside::Unsaid, Aside::Fed),
        }
    }
}

impl Awaited {
    pub(crate) fn slice(self, now: Wall, slice: Timeout) -> Option<Pause> {
        match self {
            Awaited::Until(deadline) => deadline.slice(now, slice),
            Awaited::Ending => Some(Pause::within(Elapsed::from(slice), slice)),
            Awaited::Never => None,
        }
    }
}

impl From<&Call> for Command {
    fn from(call: &Call) -> Command {
        let mut command = Command::new(call.program.as_ref());
        let input = call.fed.as_ref().map_or_else(Stdio::null, |_fed| Stdio::piped());
        let [out, err] = match (call.lasting, call.output) {
            (Lasting::Detached, _) => [Stdio::null(), Stdio::null()],
            (_, Output::Captured) => [Stdio::piped(), Stdio::piped()],
            (_, Output::Inherited) => [Stdio::inherit(), Stdio::inherit()],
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
