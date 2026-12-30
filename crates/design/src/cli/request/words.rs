use console_ports::Shown;
use invariants::Ignoring;
use json_ports::{Encode, Json};

use super::ignored::Ignored;

#[derive(Clone, Copy, Debug)]
pub struct Encoded;

impl Encoded {
    pub fn lines<'value, E: Encode + 'value>(values: impl IntoIterator<Item = &'value E>) -> Shown {
        let encoded = values.into_iter().filter_map(|value| Json::Compact.written(value).ignoring(Ignored::Unencoded));
        Shown::said(encoded.map(|line| line.to_string()).collect::<Vec<String>>().join("\n"))
    }
}
