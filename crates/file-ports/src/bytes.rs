use std::fmt;
use std::str::Utf8Error;

use crate::Text;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bytes(Vec<u8>);

impl Bytes {
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Bytes {
        Bytes(bytes)
    }

    #[must_use]
    pub fn mended(&self) -> Text {
        let chunks = self.0.utf8_chunks();
        let valid = chunks.flat_map(|chunk| [chunk.valid(), if chunk.invalid().is_empty() { "" } else { "\u{FFFD}" }]);
        Text::new(valid.collect())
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
