use std::path::PathBuf;

use port_core::Request;
use timer_ports::Deadline;

use crate::{Call, Printed, Ran};

pub trait Command: Request {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call;

    fn answer(ran: Option<&Ran>) -> Self::Answer;
}

pub trait Heard: Sized {
    type Unheard;

    fn heard(printed: &Printed) -> Result<Self, Self::Unheard>;
}

#[derive(Debug, thiserror::Error)]
pub enum Unanswered<Unheard> {
    #[error("the program did not finish with output")]
    Unrun,
    #[error("the program's output does not read as its answer")]
    Unheard(#[source] Unheard),
}
