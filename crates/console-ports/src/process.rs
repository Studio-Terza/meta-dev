use std::env::{args_os, var_os, vars_os};
use std::ffi::{OsStr, OsString};
use std::io::{self, Stderr, Stdout, stderr, stdin, stdout};
use std::process::ExitCode;

use crate::{Answer, Argument, Environment, Heard, Variable, Variables};
use newtype::Newtype;
use port_derive::Real;

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct Process;

impl Process {
    pub fn stream<Ended>(respond: impl FnOnce(Vec<Argument>, &mut Stdout, &mut Stderr) -> Ended) -> Ended {
        respond(args_os().skip(1).map(Argument::new).collect(), &mut stdout(), &mut stderr())
    }

    pub fn tell(parse: impl FnOnce(Vec<Argument>) -> Answer) -> ExitCode {
        Process::stream(|arguments, out, err| parse(arguments).written(out, err))
    }
}

impl Environment for Process {
    fn variable(&self, name: &OsStr) -> Option<OsString> {
        var_os(name)
    }

    fn variables(&self) -> Variables {
        vars_os().map(|(name, value)| Variable::new(name, value)).collect()
    }

    fn input(&self) -> io::Result<Heard> {
        io::read_to_string(stdin()).map(Heard::new)
    }
}
