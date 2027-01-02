use file_ports::{Bytes, Size};
use json_ports::JsonFailure;

use super::Read;
use crate::record::Parsed;

impl Read {
    pub fn complete(bytes: &Bytes, from: Size) -> Result<Read, JsonFailure> {
        let consumed = bytes.whole_lines();
        let parsed = consumed.legible().parsed::<Parsed>()?;
        Ok(parsed.read(from.past(consumed.size())))
    }
}
