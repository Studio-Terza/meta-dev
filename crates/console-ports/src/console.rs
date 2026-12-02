use std::io::{self, Write};

use port_core::{Pass, port};

use crate::Process;

#[port]
pub trait Console {
    fn said(&self, line: &str) -> io::Result<Said>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said(String);

impl ConsoleFiller for Process {
    fn said(&self, _pass: Pass<'_, console_ops::Said>, line: &str) -> io::Result<Said> {
        let mut standard = io::stdout().lock();
        writeln!(standard, "{line}").and_then(|()| standard.flush())?;
        Ok(Said(line.to_owned()))
    }
}

impl AsRef<str> for Said {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
