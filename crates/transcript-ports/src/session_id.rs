mod ignored;

use std::path::Path;

use invariants::Ignoring;
use newtype::{Arbitrary, Checked, CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;
use ignored::Ignored;

#[derive(Newtype, Arbitrary, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct SessionId(String);

impl SessionId {
    const TRANSCRIPT: &'static str = "jsonl";

    #[must_use]
    pub fn transcript(path: &Path) -> Option<SessionId> {
        path.extension().filter(|extension| *extension == SessionId::TRANSCRIPT)?;
        let stem = path.file_stem()?.to_string_lossy().into_owned();
        SessionId::try_new(stem).ignoring(Ignored::NotATranscript)
    }
}

impl Checked for SessionId {
    type Error = Blank;

    fn checked(text: &String) -> Result<&String, Blank> {
        text.chars().next().map(|_first| text).ok_or(Blank)
    }
}
