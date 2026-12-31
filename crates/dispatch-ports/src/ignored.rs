use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(serialize = "a program that exits before reading all its input is judged by its exit and output alone")]
    Unfed,
    #[strum(serialize = "a run being dropped has nobody left to tell that its kill could not be sent")]
    Unsignalled,
    #[strum(serialize = "a child killed as its run is dropped is already leaving, so its exit has no reader")]
    Unreaped,
    #[strum(serialize = "a run whose caller has gone has nobody left to hand its child's exit to")]
    Unsent,
}

impl Ignore for Ignored {}
