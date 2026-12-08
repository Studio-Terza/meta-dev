invariants::ignored! {
    pub(crate) enum Ignored {
        Unfed => "a program that exits before reading all its input is judged by its exit and output alone",
        Unsignalled => "a run being dropped has nobody left to tell that its kill could not be sent",
        Unreaped => "a child killed as its run is dropped is already leaving, so its exit has no reader",
    }
}
