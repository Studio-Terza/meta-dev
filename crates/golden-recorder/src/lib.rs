use file_ports::{Bytes, FileFailure, Files, Location, Text};
use grammar::lines::Lines;
use json_derive::Ours;
use json_ports::Json;
use number_ports::Count;

#[derive(serde::Serialize, serde::Deserialize, Ours, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub path: Location,
    pub text: Text,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Records(Vec<Record>);

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[display("recorded {_0} goldens\n")]
pub struct Recorded(Count);

impl From<Vec<Record>> for Records {
    fn from(records: Vec<Record>) -> Records {
        Records(records)
    }
}

impl From<&Text> for Records {
    fn from(output: &Text) -> Records {
        Records(Lines::from(output).into_iter().flat_map(|line| Json::read(&line)).collect())
    }
}

impl Records {
    pub fn written(&self, files: &impl Files) -> Result<Recorded, FileFailure> {
        let written = self.0.iter().map(|record| files.write(&record.path, Bytes::from(&record.text)));
        Ok(Recorded(Count::of(written.collect::<Result<Vec<_>, FileFailure>>()?)))
    }
}
