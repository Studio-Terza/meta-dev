use file_ports::{Fault, Text};
use toml_ports::Unread;

#[derive(Debug, thiserror::Error)]
pub enum Unanswered<Unheard> {
    #[error("the program did not finish with output")]
    Unrun,
    #[error("the program's output does not read as its answer")]
    Unheard(#[source] Unheard),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum DispatchFailure {
    #[error("cannot start the program: {0}")]
    Spawn(#[source] Fault),
    #[error("cannot read the program's output: {0}")]
    Collect(#[source] Fault),
    #[error("{0} is not a program of the package under test")]
    Foreign(Text),
    #[error("a thread exchanging input and output with the program ended abnormally")]
    Unjoined,
    #[error("the pace of waiting on a program does not read as seconds: {0}")]
    Unpaced(#[from] Unread),
}
