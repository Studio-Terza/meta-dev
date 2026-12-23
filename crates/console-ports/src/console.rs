use std::io::{Write, stdout};

use file_ports::Fault;
use port_core::{Pass, Serve};

use crate::{Flushed, Process, Shown};

impl Serve<Shown> for Process {
    fn served(&self, _pass: Pass<'_, Shown>, line: Shown) -> Result<Flushed, Fault> {
        let mut standard = stdout().lock();
        writeln!(standard, "{line}").and_then(|()| standard.flush())?;
        Ok(Flushed)
    }
}
