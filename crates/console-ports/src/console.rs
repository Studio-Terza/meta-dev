use std::io::{self, Write, stdout};

use port_core::{Pass, Serve};

use crate::{Process, Shown};

impl Serve<Shown> for Process {
    fn served(&self, _pass: Pass<'_, Shown>, line: Shown) -> io::Result<Shown> {
        let mut standard = stdout().lock();
        writeln!(standard, "{}", line.read()).and_then(|()| standard.flush())?;
        Ok(line)
    }
}
