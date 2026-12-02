use crate::Printed;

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
