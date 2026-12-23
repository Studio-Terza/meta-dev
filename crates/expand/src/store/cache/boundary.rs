mod declared;
mod unexpanded;

use declared::Column;
pub use declared::{Described, Nullable, Storage};
use digest_ports::Digested;
use file_ports::{FileFailure, Files, Location, Text};
use json_ports::Json;
pub use unexpanded::Unexpanded;

#[derive(Debug, serde::Deserialize)]
pub struct Entry {
    describe: Describe,
}

#[derive(Debug, serde::Deserialize)]
struct Describe {
    columns: Vec<Column>,
    parameters: Parameters,
    nullable: Vec<Nullable>,
}

#[derive(Debug, serde::Deserialize)]
enum Parameters {
    Right(usize),
}

impl Entry {
    #[must_use]
    pub fn cached(sql: &Text) -> Location {
        Location::from(format!(".sqlx/query-{}.json", Digested::of(sql)))
    }

    pub fn found(sql: &Text, files: &impl Files) -> Result<Entry, Unexpanded> {
        let path = Entry::cached(sql);
        let text = files.read_text(&path).map_err(|failed| match failed {
            FileFailure::Missing(_) => Unexpanded::Uncached(path.clone()),
            FileFailure::Failed(_) => Unexpanded::Unread { path: path.clone(), source: failed },
        })?;
        Json::read(&text).map_err(|failed| Unexpanded::Unparsed { path, source: failed })
    }

    pub fn columns(self, given: usize) -> Result<Vec<Described>, Unexpanded> {
        let Parameters::Right(wanted) = self.describe.parameters;
        let nullable = self.describe.nullable;
        let columns = self.describe.columns.into_iter().enumerate();
        let described =
            columns.map(|(at, column)| column.described(nullable.get(at).copied().unwrap_or(Nullable::Possible)));
        if wanted == given { Ok(described.collect()) } else { Err(Unexpanded::Unbound { wanted, given }) }
    }
}
