use crate::Complained;

#[derive(Debug, thiserror::Error)]
pub enum Unanswered {
    #[error("the program failed: {0}")]
    Failed(Complained),
    #[error("{0}")]
    Unread(Complained),
    #[error("the program ran past its deadline")]
    Overdue,
}
