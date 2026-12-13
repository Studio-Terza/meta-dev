use grammar::Grammar;
use grammar::bare::Bare;
use newtype::{Checked, Passed};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};

#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not a message uuid, which is one bare word of letters, digits, '_' and '-', not starting with '-'")]
pub struct Unbare(String);

#[derive(
    Newtype, Arbitrary, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[newtype(checked, strategy = "[A-Za-z0-9_][A-Za-z0-9_-]{0,36}")]
pub struct Uuid(String);

impl Uuid {
    pub fn said<'held, Held>(&'held self, built: impl FnOnce(&'held str) -> Held) -> Held {
        built(&self.0)
    }
}

impl Checked for Uuid {
    type Error = Unbare;

    fn checked(text: &Self::Inner) -> Result<Passed, Unbare> {
        Bare::read(text).map(|_bare| Passed).ok_or_else(|| Unbare(text.clone()))
    }
}
