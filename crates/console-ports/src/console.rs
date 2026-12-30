use std::io::{self, Write, stdout};

use port_core::{Pass, Serve};

use crate::{Process, Shown};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said;

impl Serve<Shown> for Process {
    fn served(&self, _pass: Pass<'_, Shown>, line: Shown) -> io::Result<Said> {
        let mut standard = stdout().lock();
        writeln!(standard, "{line}").and_then(|()| standard.flush())?;
        Ok(Said)
    }
}
