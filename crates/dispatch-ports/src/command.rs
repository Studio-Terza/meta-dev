use std::path::PathBuf;

use port_core::Request;
use timer_ports::Deadline;

use crate::{Call, Ran};

pub trait Command: Request {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call;

    fn answer(ran: Option<&Ran>) -> Self::Answer;
}
