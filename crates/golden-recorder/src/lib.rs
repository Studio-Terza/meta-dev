use console_ports::Shown;
use file_ports::{Location, Text};
use json_ports::{Json, JsonFailure};
use machine::{Ended, File, Refusal, State, Write, Written as Filed};
use newtype::{Deserialize, Display, Newtype, Ours, Serialize};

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

#[derive(State, Debug)]
#[state(Next = Ended<Result<Recorded, Refusal>>, by = Records::writing)]
pub struct Writing {
    #[asks]
    writes: Vec<Write>,
}

impl From<Vec<Record>> for Records {
    fn from(records: Vec<Record>) -> Records {
        Records(records)
    }
}

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorded(usize);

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

    #[must_use]
    pub fn asked(self) -> Writing {
        let Records(records) = self;
        let writes = records
            .into_iter()
            .map(|Record { path: Destination(path), text: Written(text) }| {
                Write(File::new(Location::from(path.as_str())), Text::new(text))
            })
            .collect();
        Writing { writes }
    }

    fn writing(_state: Writing, wrote: Vec<Result<Filed, Refusal>>) -> Ended<Result<Recorded, Refusal>> {
        Ended(wrote.into_iter().collect::<Result<Vec<Filed>, Refusal>>().map(|filed| Recorded(filed.len())))
    }
}
