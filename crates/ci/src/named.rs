use console_ports::Shown;
use file_ports::{Location, Outside};
use machine::File as Asked;
use newtype_derive::{Deserialize, Display, Measure, Newtype, Serialize};

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct File(Location);

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(String);

#[derive(Newtype, Measure, Serialize, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Count(usize);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row(String);

impl File {
    pub(crate) fn joined(&self, below: &File) -> File {
        File(self.0.join(&below.0))
    }

    pub(crate) fn numbered(&self, at: Count) -> File {
        File(self.0.join(at.to_string()))
    }

    pub(crate) fn asked(&self) -> Asked {
        Asked::new(self.0.clone())
    }

    pub(crate) fn inside(&self, root: &Location) -> Result<File, Outside> {
        self.0.strip_prefix(root).map(File)
    }

    pub(crate) fn shown(&self) -> Shown {
        Shown::said(self.0.display())
    }
}

impl Count {
    pub(crate) fn of<Held>(held: &[Held]) -> Count {
        Count(held.len())
    }

    pub(crate) fn shared(self, over: Count) -> Count {
        Count(self.0.div_ceil(over.0.max(1)).max(1))
    }

    pub(crate) fn each(self) -> Vec<Count> {
        (0..self.0).map(Count).collect()
    }

    pub(crate) fn held<Held>(self, among: &[Held]) -> Option<&Held> {
        among.get(self.0)
    }

    pub(crate) fn blank<Held: Clone>(self, held: &Held) -> Vec<Held> {
        vec![held.clone(); self.0]
    }
}
