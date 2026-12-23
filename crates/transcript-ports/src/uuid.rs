use file_ports::Text;
use grammar::Grammar;
use grammar::bare::Bare;
use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};

#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not a message uuid, which is one bare word of letters, digits, '_' and '-', not starting with '-'")]
pub struct Unbare(Text);

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Uuid(Text);

impl Uuid {
    pub fn said<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&self.0)
    }
}

impl Checked for Uuid {
    type Error = Unbare;

    fn checked(text: &Text) -> Result<Passed, Unbare> {
        Bare::read(text).map(|_bare| Passed).ok_or_else(|| Unbare(text.clone()))
    }
}
