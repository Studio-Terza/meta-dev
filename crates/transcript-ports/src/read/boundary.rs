use super::Read;
use crate::{Cursor, Line};

impl Read {
    #[must_use]
    pub fn complete(bytes: &[u8], cursor: Cursor) -> Read {
        let consumed = bytes.iter().rposition(|byte| *byte == b'\n').map_or(0, |last| last.saturating_add(1));
        Line::parsed(bytes.get(..consumed).unwrap_or_default()).read(cursor.advanced(consumed))
    }
}
