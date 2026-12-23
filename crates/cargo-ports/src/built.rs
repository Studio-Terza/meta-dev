use gh_ports::CommitSha;
use newtype_derive::Newtype;

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Built(Option<CommitSha>);

impl Built {
    #[must_use]
    pub fn embedded() -> Built {
        Built(option_env!("DESIGN_HEAD").and_then(|head| head.parse().into_iter().next()))
    }
}
