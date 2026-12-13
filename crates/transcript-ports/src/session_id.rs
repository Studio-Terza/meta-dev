mod ignored;

use file_ports::{Location, Naming};
use invariants::Ignoring;
use newtype::{Checked, Passed};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};

use crate::blank::Blank;
use ignored::Ignored;

#[derive(
    Newtype, Arbitrary, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[newtype(checked)]
pub struct SessionId(String);

impl SessionId {
    const TRANSCRIPT: &'static str = "jsonl";

    #[must_use]
    pub fn transcript(path: &Location) -> Option<SessionId> {
        path.name(Naming::Extension).filter(|extension| *extension == SessionId::TRANSCRIPT)?;
        let stem = path.name(Naming::Stem)?.to_string_lossy().into_owned();
        SessionId::try_new(stem).ignoring(Ignored::NotATranscript)
    }
}

impl Checked for SessionId {
    type Error = Blank;

    fn checked(text: &Self::Inner) -> Result<Passed, Blank> {
        text.chars().next().map(|_first| Passed).ok_or(Blank)
    }
}
