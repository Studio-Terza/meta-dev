use file_ports::{Bytes, Text};
use number_ports::Count;
use pipeline::Measure;

use super::Read;
use crate::{Cursor, Line};

impl Read {
    #[must_use]
    pub fn complete(bytes: &Bytes, cursor: Cursor) -> Read {
        let ended = Bytes::ended(bytes);
        Line::parsed(&Text::mended(&ended)).read(cursor.joined(Cursor::new(Count::of(ended.as_ref()))))
    }
}
