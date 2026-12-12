use std::io::{self, Write, stdout};

use port_core::{Pass, Serve};

use crate::{Process, Said, Shown};

impl Serve<Shown> for Process {
    fn served(&self, _pass: Pass<'_, Shown>, line: Shown) -> io::Result<Said> {
        let mut standard = stdout().lock();
        writeln!(standard, "{}", line.read()).and_then(|()| standard.flush())?;
        Ok(Said::new(line.read().to_owned()))
    }
}
