use dispatch_ports::Shell;
use file_ports::{FileFailure, Filed, Files, Text};
use newtype::Wrapping;
use timer_ports::Clock;

use crate::failure::Failure;
use crate::named::File;

#[derive(Debug)]
pub(crate) struct Ports<'run, F, C, S> {
    files: &'run F,
    clock: &'run C,
    shell: &'run S,
}

impl<'run, F: Files, C: Clock, S: Shell> Ports<'run, F, C, S> {
    pub(crate) fn new(files: &'run F, clock: &'run C, shell: &'run S) -> Ports<'run, F, C, S> {
        Ports { files, clock, shell }
    }

    pub(crate) fn clock(&self) -> &C {
        self.clock
    }

    pub(crate) fn shell(&self) -> &S {
        self.shell
    }

    pub(crate) fn read(&self, file: &File) -> Result<Text, Failure> {
        self.files.read_text(file.inner()).map_err(|source| Failure::Unreadable { path: file.clone(), source })
    }

    pub(crate) fn filed(
        &self,
        file: &File,
        filing: impl FnOnce(&F, &File) -> Result<Filed, FileFailure>,
    ) -> Result<Filed, Failure> {
        filing(self.files, file).map_err(|source| Failure::Unwritable { path: file.clone(), source })
    }
}
