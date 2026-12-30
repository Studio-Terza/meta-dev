use file_ports::{Bytes, Size};

use super::Read;
use crate::Line;

impl Read {
    #[must_use]
    pub fn complete(bytes: &Bytes, from: Size) -> Read {
        let consumed = bytes.whole_lines();
        Line::parsed(&consumed.to_string()).read(from.past(consumed.size()))
    }
}
