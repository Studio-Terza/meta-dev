use file_ports::Bytes;
use number_ports::Count;
use pipeline::Measure;

use super::Read;
use crate::{Cursor, Line};

impl Read {
    #[must_use]
    pub fn complete(bytes: &Bytes, cursor: Cursor) -> Read {
        let whole = bytes.as_ref();
        let consumed = whole.iter().rposition(|byte| *byte == b'\n').map_or(0, |last| last.saturating_add(1));
        let ended = Bytes::new(whole.get(..consumed).unwrap_or_default().to_vec());
        Line::parsed(&ended.mended()).read(cursor.joined(Cursor::new(Count::new(consumed))))
    }
}
