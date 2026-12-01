use std::io::{self, Write};

use port_core::{Pass, port};

use crate::Process;

#[port]
pub trait Console {
    fn said(&self, line: &str) -> io::Result<()>;
}

impl ConsoleFiller for Process {
    fn said(&self, _pass: Pass<'_, console_ops::Said>, line: &str) -> io::Result<()> {
        let mut standard = io::stdout().lock();
        writeln!(standard, "{line}").and_then(|()| standard.flush())
    }
}
