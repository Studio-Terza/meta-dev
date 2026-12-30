use std::fmt;
use std::str::FromStr;

use console_ports::Shown;
use file_ports::{Bytes, FileFailure, Files, Location};
use json_derive::{Foreign, Ours};
use json_ports::{Json, JsonFailure};
use newtype::Count;

#[derive(serde::Serialize, serde::Deserialize, Ours, Clone, Debug, PartialEq, Eq)]
pub struct Record {
    path: Location,
    text: Shown,
}

#[derive(Foreign, Debug, PartialEq, Eq)]
pub struct Records(Vec<Record>);

impl From<Vec<Record>> for Records {
    fn from(records: Vec<Record>) -> Records {
        Records(records)
    }
}

impl Record {
    const MARK: &'static str = "golden-record ";

    #[must_use]
    pub fn new(path: &Location, text: &Shown) -> Record {
        Record { path: path.clone(), text: text.clone() }
    }
}

impl fmt::Display for Record {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = Json::Compact.written(self).map_err(|_unwritten| fmt::Error)?;
        write!(formatter, "{}{line}", Record::MARK)
    }
}

impl FromStr for Records {
    type Err = JsonFailure;

    fn from_str(text: &str) -> Result<Records, JsonFailure> {
        let marked = text.match_indices(Record::MARK).filter_map(|(at, mark)| text.get(at + mark.len()..));
        Ok(Records(marked.filter_map(Json::first::<Record>).collect::<Result<_, _>>()?))
    }
}

impl Records {
    pub fn written(&self, files: &impl Files) -> Result<Count, FileFailure> {
        let refused = self
            .0
            .iter()
            .map(|Record { path, text }| files.write(path, Bytes::new(text.to_string().into_bytes())).map(|_filed| ()))
            .find(Result::is_err);
        refused.transpose()?;
        Ok(Count::of(&self.0))
    }
}
