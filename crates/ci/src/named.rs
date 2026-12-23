use console_ports::Argument;
use file_ports::{Location, Outside, Text};
use grammar::lines::{Fields, Lines};
use machine::File as Asked;
use newtype_derive::{Deserialize, Display, Newtype};
use number_ports::Count;

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct File(Location);

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(Text);

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Assigned {
    Crates,
    Shards,
}

#[derive(Debug, thiserror::Error)]
#[error("a numstat row is not added, deleted and path separated by tabs: {0}")]
pub(crate) struct Unsplit(Text);

pub(crate) trait Argued: Sized {
    fn argued(given: &[Argument]) -> Option<Self>;
}

impl From<&Argument> for File {
    fn from(argument: &Argument) -> File {
        File(Location::from(argument))
    }
}

impl Unsplit {
    pub(crate) fn paths(numstat: &Text) -> Result<Vec<Location>, Unsplit> {
        let rows = Lines::from(numstat).into_iter().map(|line| match Fields::from(&line).as_ref() {
            [_added, _deleted, path] => Ok(Location::from(path)),
            _ => Err(Unsplit(line)),
        });
        rows.collect()
    }
}

impl File {
    pub(crate) fn holding(&self, below: impl Into<Location>) -> File {
        File(self.0.join(below))
    }

    pub(crate) fn numbered(&self, at: Count) -> File {
        self.holding(&Text::told(&at))
    }

    pub(crate) fn asked(&self) -> Asked {
        Asked::new(self.0.clone())
    }

    pub(crate) fn inside(&self, root: &Location) -> Result<File, Outside> {
        self.0.strip_prefix(root).map(File)
    }
}
