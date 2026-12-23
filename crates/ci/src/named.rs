use console_ports::Shown;
use file_ports::{Location, Outside, Text};
use machine::File as Asked;
use newtype_derive::{Deserialize, Display, Newtype};
use number_ports::Count;

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct File(Location);

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(Text);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row(Text);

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
