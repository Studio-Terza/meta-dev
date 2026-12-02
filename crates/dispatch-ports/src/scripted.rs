use std::collections::BTreeMap;
use std::io;

use port_core::Pass;

use crate::{Call, DispatchFailure, Ran, ShellFiller, shell_ops};

#[derive(Clone, Debug, Default)]
pub struct Scripted {
    answers: BTreeMap<String, Ran>,
}

impl Scripted {
    fn answered(&self, call: &Call) -> Result<Ran, DispatchFailure> {
        let found = self.answers.get(call.program()).cloned();
        found.ok_or_else(|| DispatchFailure::Spawn(io::Error::from(io::ErrorKind::NotFound)))
    }
}

impl<Program: Into<String>> FromIterator<(Program, Ran)> for Scripted {
    fn from_iter<Answers: IntoIterator<Item = (Program, Ran)>>(answers: Answers) -> Scripted {
        Scripted { answers: answers.into_iter().map(|(program, ran)| (program.into(), ran)).collect() }
    }
}

impl ShellFiller for Scripted {
    fn ran(&self, _pass: Pass<'_, shell_ops::Ran>, call: &Call) -> Result<Ran, DispatchFailure> {
        self.answered(call)
    }

    fn fanned(&self, _pass: Pass<'_, shell_ops::Fanned>, calls: &[Call]) -> Vec<Result<Ran, DispatchFailure>> {
        calls.iter().map(|call| self.answered(call)).collect()
    }
}
