#![deny(clippy::wildcard_enum_match_arm)]

use std::path::PathBuf;

use dispatch_ports::{Call, Command, Ran};
use port_core::Request;
use timer_ports::Deadline;

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct HookInstall;

impl HookInstall {
    const PROGRAM: &'static str = "design";
}

impl Command for HookInstall {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let installed = ["--workspace", ".", "hook", "--install"].map(str::to_owned).to_vec();
        Call::new(HookInstall::PROGRAM, installed, directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}
