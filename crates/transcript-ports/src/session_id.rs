mod ignored;

use file_ports::{Location, Naming, Text};
use invariants::Ignoring;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};

use crate::blank::Blank;
use ignored::Ignored;

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct SessionId(Text);

impl SessionId {
    #[must_use]
    pub fn transcript(path: &Location) -> Option<SessionId> {
        path.name(Naming::Extension).filter(|extension| *extension == Location::from("jsonl"))?;
        SessionId::try_new(Text::told(&path.name(Naming::Stem)?)).ignoring(Ignored::NotATranscript)
    }
}

impl Checked for SessionId {
    type Error = Blank;

    fn checked(text: Text) -> Result<SessionId, Blank> {
        Blank::unless(text, SessionId)
    }
}
