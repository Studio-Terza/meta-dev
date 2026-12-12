use std::io::{self, Write, stdout};

use port_core::{Pass, Serve};

use crate::{Process, Shown};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said(String);

impl Serve<Shown> for Process {
    fn served(&self, _pass: Pass<'_, Shown>, line: Shown) -> io::Result<Said> {
        let mut standard = stdout().lock();
        writeln!(standard, "{}", line.read()).and_then(|()| standard.flush())?;
        Ok(Said(line.read().to_owned()))
    }
}

impl AsRef<str> for Said {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
