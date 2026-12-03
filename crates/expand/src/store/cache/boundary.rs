mod declared;
mod unexpanded;

use declared::Column;
pub use declared::{Described, Nullable, Storage};
use file_ports::{FileFailure, Files, Location};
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
        let named = file.to_string();
        let path = Location::from(Self::DIRECTORY).join(&named);
        let text = files.read_text(&path).map_err(|failed| match failed {
            FileFailure::Missing(_) => Unexpanded::Uncached(file),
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
        let nullable = self.describe.nullable.into_iter().chain(std::iter::repeat(Nullable::Possible));
        self.describe.columns.into_iter().zip(nullable).map(|(column, null)| column.described(null)).collect()
    }
}
