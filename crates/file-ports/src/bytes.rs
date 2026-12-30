use std::fmt;
use std::fs::File;
use std::io::{self, Write};
use std::string::FromUtf8Error;

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::{Size, Text};

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bytes(Vec<u8>);

impl Bytes {
    const FOLLOWER: u8 = 0b1000_0000;
    const FOLLOWED: u8 = 0b1011_1111;
    const REPLACEMENT: &'static str = "\u{FFFD}";

    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Bytes {
        Bytes(bytes)
    }

    pub fn text(self) -> Result<Text, FromUtf8Error> {
        String::from_utf8(self.0).map(Text::new)
    }

    #[must_use]
    pub fn legible(&self) -> Text {
        Text::new(self.to_string())
    }

    #[must_use]
    pub fn from_a_whole_letter(self) -> Bytes {
        let follows = |byte: &u8| matches!(byte, Bytes::FOLLOWER..=Bytes::FOLLOWED);
        Bytes(self.0.into_iter().skip_while(follows).collect())
    }

    #[must_use]
    pub fn whole_lines(&self) -> Bytes {
        let ended = self.0.iter().rposition(|byte| *byte == b'\n').map_or(0, |last| last.saturating_add(1));
        Bytes(self.0.iter().copied().take(ended).collect())
    }

    #[must_use]
    pub fn size(&self) -> Size {
        Size::new(u64::try_from(self.0.len()).ignoring(Ignored::Uncountable).unwrap_or(u64::MAX))
    }

    pub(crate) fn written(&self, mut file: File) -> io::Result<File> {
        file.write_all(&self.0)?;
        Ok(file)
    }
}

impl fmt::Display for Bytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let read = self
            .0
            .utf8_chunks()
            .flat_map(|chunk| [chunk.valid(), chunk.invalid().first().map_or("", |_unread| Bytes::REPLACEMENT)]);
        formatter.write_str(&read.collect::<String>())
    }
}

impl<Shown: fmt::Display + ?Sized> From<&Shown> for Bytes {
    fn from(shown: &Shown) -> Bytes {
        let mut bytes = Vec::new();
        write!(bytes, "{shown}").ignoring(Ignored::Unformattable).map_or_else(Bytes::default, |()| Bytes(bytes))
    }
}
