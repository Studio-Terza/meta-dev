#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a program that exits before reading all its input is judged by its exit and output alone")]
    Unfed,
    #[error("a run being dropped has nobody left to tell that its kill could not be sent")]
    Unsignalled,
    #[error("a child killed as its run is dropped is already leaving, so its exit has no reader")]
    Unreaped,
    #[error("a run whose caller has gone has nobody left to hand its child's exit to")]
    Unsent,
}
