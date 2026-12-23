use std::env::{args_os, vars_os};
use std::io::{self, stderr, stdin, stdout};

use file_ports::{Fault, Text};
use invariants::Ignoring;
use port_derive::Real;

use crate::ignored::Ignored;
use crate::{Answer, Argument, Environment, Exit, Flushed, Variable, Variables};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct Process;

impl Process {
    pub fn tell(answered: impl FnOnce(Vec<Argument>) -> Answer) -> Exit {
        let mut spoken = args_os().map(Argument::new);
        let _program: Option<Argument> = spoken.next();
        let answer = answered(spoken.collect());
        let written = answer.written(&mut stdout(), &mut stderr()).ignoring(Ignored::Unwritable);
        written.map_or(Exit::Failed, |Flushed| answer.code)
    }
}

impl Environment for Process {
    fn variables(&self) -> Variables {
        let named = vars_os().map(|(name, value)| [name, value].map(Argument::new));
        named.map(|[name, value]| Variable { name, value }).collect()
    }

    fn input<Heard: From<Text>>(&self) -> Result<Heard, Fault> {
        Ok(Text::new(io::read_to_string(stdin())?).into())
    }
}
