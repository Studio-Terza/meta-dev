use file_ports::{Bytes, Size};

use super::Read;
use crate::record::Parsed;

impl Read {
    #[must_use]
    pub fn complete(bytes: &Bytes, from: Size) -> Read {
        let consumed = bytes.whole_lines();
        let Ok(parsed) = consumed.legible().parsed::<Parsed>();
        parsed.read(from.past(consumed.size()))
    }
}
