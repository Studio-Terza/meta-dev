mod declared;
mod unexpanded;

use declared::Column;
pub use declared::{Described, Nullable, Storage};
use file_ports::{FileFailure, Files};
use json_ports::{Decode, Json};
pub use unexpanded::{CacheFile, Unexpanded};

#[derive(Debug, serde::Deserialize)]
pub struct Entry<Name> {
    describe: Describe<Name>,
}

#[derive(Debug, serde::Deserialize)]
struct Describe<Name> {
    columns: Vec<Column<Name>>,
    parameters: Parameters,
    nullable: Vec<Nullable>,
}

#[derive(Debug, serde::Deserialize)]
enum Parameters {
    Right(usize),
}

impl<Name: Decode> Entry<Name> {
    const DIRECTORY: &'static str = ".sqlx";

    pub fn found(sql: &str, files: &impl Files) -> Result<Entry<Name>, Unexpanded> {
        let file = CacheFile::from(sql);
        let path = file.located(Self::DIRECTORY);
        let text = files.read_text(&path).map_err(|failed| match failed {
            FileFailure::Missing(_) => Unexpanded::Uncached(path.clone()),
            FileFailure::Failed(_) => Unexpanded::Unread { path: path.clone(), source: failed },
        })?;
        let entry: Entry<Name> =
            Json::read(text.read()).map_err(|failed| Unexpanded::Unparsed { path: path.clone(), source: failed })?;
        Ok(entry)
    }

    pub fn bound(&self, given: usize) -> Result<usize, Unexpanded> {
        let Parameters::Right(wanted) = self.describe.parameters;
        (wanted == given).then_some(wanted).ok_or(Unexpanded::Unbound { wanted, given })
    }

    #[must_use]
    pub fn columns(self) -> Vec<Described<Name>> {
        let nullable = self.describe.nullable;
        let columns = self.describe.columns.into_iter().enumerate();
        columns.map(|(at, column)| column.described(nullable.get(at).copied().unwrap_or(Nullable::Possible))).collect()
    }
}
