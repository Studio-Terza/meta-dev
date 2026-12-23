use console_ports::Shown;
use file_ports::{Bytes, FileFailure, Files, Location};
use json_derive::Ours;
use json_ports::{Json, JsonFailure};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use number_ports::Count;

#[derive(serde::Serialize, serde::Deserialize, Ours, Clone, Debug, PartialEq, Eq)]
pub struct Record {
    path: Destination,
    text: Written,
}

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Destination(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Written(String);

#[derive(Debug, PartialEq, Eq)]
pub struct Records(Vec<Record>);

impl From<Vec<Record>> for Records {
    fn from(records: Vec<Record>) -> Records {
        Records(records)
    }
}

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorded(Count);

impl Record {
    const MARK: &'static str = "golden-record ";

    #[must_use]
    pub fn new(path: &Location, text: &Shown) -> Record {
        let shown: &str = text.read();
        Record { path: Destination(path.display().to_string()), text: Written(shown.to_owned()) }
    }

    pub fn marked(&self) -> Result<Shown, JsonFailure> {
        let line = Json::Compact.written(self)?;
        Ok(Shown::said(format_args!("{}{line}", Record::MARK)))
    }
}

impl Records {
    pub fn heard(output: &Shown) -> Result<Records, JsonFailure> {
        let text: &str = output.read();
        let marked = text.match_indices(Record::MARK).filter_map(|(at, mark)| text.get(at + mark.len()..));
        Ok(Records(marked.filter_map(Json::first::<Record>).collect::<Result<_, _>>()?))
    }

    pub fn written(&self, files: &impl Files) -> Result<Recorded, FileFailure> {
        let refused = self
            .0
            .iter()
            .map(|record| {
                let Record { path: Destination(path), text: Written(text) } = record;
                files.write(&Location::from(path.as_str()), Bytes::new(text.clone().into_bytes())).map(|_filed| ())
            })
            .find(Result::is_err);
        refused.transpose()?;
        Ok(Recorded(Count::of(&self.0)))
    }
}
