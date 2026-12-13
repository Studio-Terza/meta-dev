use std::ffi::{OsStr, OsString};
use std::io::{self, Stderr, Stdout, stderr, stdin, stdout};
use std::process::ExitCode;

use crate::{Answer, Argument, Environment, Heard, Inherited, Variables};
use port_derive::Real;

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct Process;

impl Process {
    pub fn stream<Ended>(respond: impl FnOnce(Vec<Argument>, &mut Stdout, &mut Stderr) -> Ended) -> Ended {
        respond(Inherited.arguments(), &mut stdout(), &mut stderr())
    }

    pub fn tell(parse: impl FnOnce(Vec<Argument>) -> Answer) -> ExitCode {
        Process::stream(|arguments, out, err| parse(arguments).written(out, err).made(|_shown, _complaint, code| code))
    }
}

impl Environment for Process {
    fn variable(&self, name: &OsStr) -> Option<OsString> {
        Inherited.variable(name)
    }

    fn variables(&self) -> Variables {
        Inherited.variables()
    }

    fn input(&self) -> io::Result<Heard> {
        io::read_to_string(stdin()).map(Heard::new)
    }
}
