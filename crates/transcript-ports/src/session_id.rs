mod ignored;

use file_ports::{Location, Naming};
use invariants::Ignoring;
use newtype::{Checked, Guarded};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};
use store_derive::Column;

use crate::blank::Blank;
use ignored::Ignored;

#[derive(
    Newtype,
    Arbitrary,
    Column,
    Display,
    CheckedDeserialize,
    Serialize,
    Clone,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
#[newtype(checked)]
pub struct SessionId(String);

impl SessionId {
    const TRANSCRIPT: &'static str = "jsonl";

    #[must_use]
    pub fn transcript(path: &Location) -> Option<SessionId> {
        path.name(Naming::Extension).filter(|extension| *extension == SessionId::TRANSCRIPT)?;
        SessionId::try_new(path.name(Naming::Stem)?.to_owned()).ignoring(Ignored::NotATranscript)
    }
}

impl Checked for SessionId {
    type Error = Blank;

    fn checked(text: &String) -> Result<&String, Blank> {
        text.chars().next().map(|_first| text).ok_or(Blank)
    }
}
