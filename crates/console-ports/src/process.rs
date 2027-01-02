use std::env::{args_os, vars_os};
use std::fmt::Display;
use std::io::{self, stderr, stdin, stdout};
use std::process::ExitCode;

use crate::{Answer, Argument, Environment, Heard, Variable, Variables};
use newtype::Newtype;

#[derive(Clone, Copy, Debug, Default)]
pub struct Process;

impl Process {
    pub fn tell<Failure: Display>(
        run: impl FnOnce(&[Argument]) -> Result<Answer, Failure>,
    ) -> io::Result<ExitCode> {
        let arguments: Vec<Argument> = args_os().skip(1).map(Argument::new).collect();
        Answer::answered(run(&arguments)).written(&mut stdout(), &mut stderr())
    }
}

impl Environment for Process {
    fn variables(&self) -> Variables {
        vars_os().map(|(name, value)| Variable::new(name, value)).collect()
    }

    fn input(&self) -> io::Result<Heard> {
        io::read_to_string(stdin()).map(Heard::new)
    }
}
