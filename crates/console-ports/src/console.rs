use std::io::{Write, stdout};

use file_ports::{Fault, Joint};
use port_core::Serve;

use crate::{Flushed, Process, Shown};

impl Serve<Shown> for Process {
    fn ask(&self, line: Shown) -> Result<Flushed, Fault> {
        let mut standard = stdout().lock();
        let written = Joint::Lines.joining([line]);
        standard.write_all(written.as_ref().as_bytes()).and_then(|()| standard.flush())?;
        Ok(Flushed)
    }
}
