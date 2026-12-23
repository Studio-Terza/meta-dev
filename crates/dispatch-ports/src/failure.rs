use file_ports::Fault;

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
    #[error("a thread exchanging input and output with the program ended abnormally")]
    Unjoined,
}
