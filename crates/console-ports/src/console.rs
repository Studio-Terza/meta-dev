use std::io::{self, Write, stdout};

use port_core::{Pass, Serve};

use crate::{Flushed, Process, Shown};

impl Serve<Shown> for Process {
    fn served(&self, _pass: Pass<'_, Shown>, line: Shown) -> io::Result<Flushed> {
        let mut standard = stdout().lock();
        writeln!(standard, "{}", line.read()).and_then(|()| standard.flush()).map(|()| Flushed)
    }
}
