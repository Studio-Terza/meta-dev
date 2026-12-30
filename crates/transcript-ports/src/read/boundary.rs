use file_ports::Bytes;

use super::Read;
use crate::{Cursor, Line, ReadFailure};

impl Read {
    pub fn complete(bytes: &Bytes, cursor: Cursor) -> Result<Read, ReadFailure> {
        let consumed = bytes.whole_lines();
        let parsed = Line::parsed(&consumed.to_string());
        Ok(parsed.read(cursor.advanced(consumed.size()).ok_or(ReadFailure::Uncounted(cursor))?))
    }
}
