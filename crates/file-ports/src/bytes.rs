use std::fmt;
use std::str::Utf8Error;

use crate::Text;

#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct Bytes(Vec<u8>);

impl Bytes {
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Bytes {
        Bytes(bytes)
    }

    #[must_use]
    pub fn ended(bytes: &Bytes) -> Bytes {
        let last = bytes.0.iter().rposition(|byte| *byte == b'\n');
        Bytes(last.and_then(|end| bytes.0.get(..=end)).unwrap_or_default().to_vec())
    }
}

impl Text {
    #[must_use]
    pub fn mended(bytes: &Bytes) -> Text {
        let mended = bytes.0.utf8_chunks().flat_map(|chunk| {
            let lost = (!chunk.invalid().is_empty()).then_some(char::REPLACEMENT_CHARACTER);
            chunk.valid().chars().chain(lost)
        });
        Text::new(mended.collect())
    }
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Untexted(#[from] Utf8Error);

impl TryFrom<&Bytes> for Text {
    type Error = Untexted;

    fn try_from(bytes: &Bytes) -> Result<Text, Untexted> {
        Ok(Text::from(str::from_utf8(&bytes.0)?))
    }
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl<Shown: fmt::Display + ?Sized> From<&Shown> for Bytes {
    fn from(shown: &Shown) -> Bytes {
        Bytes(shown.to_string().into_bytes())
    }
}
