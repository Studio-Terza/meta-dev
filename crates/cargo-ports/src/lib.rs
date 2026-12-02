#![deny(clippy::wildcard_enum_match_arm)]

use std::path::PathBuf;

use dispatch_ports::{Call, Command, Ran};
use port_core::Request;
use timer_ports::Deadline;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct Install {
    package: PathBuf,
}

impl Install {
    const PROGRAM: &'static str = "cargo";

    #[must_use]
    pub fn new(package: PathBuf) -> Install {
        Install { package }
    }
}

impl Command for Install {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let package = self.package.to_string_lossy().into_owned();
        let installed =
            ["install".to_owned(), "--path".to_owned(), package, "--locked".to_owned(), "--force".to_owned()];
        Call::new(Install::PROGRAM, installed.to_vec(), directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}
