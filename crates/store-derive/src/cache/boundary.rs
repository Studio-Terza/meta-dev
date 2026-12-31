mod declared;
mod unexpanded;

pub use declared::Described;
use declared::{Column, Nullable};
use digest_ports::Digested;
use file_ports::{Disk, FileFailure, Files, Location};
use json_ports::{Decode, Foreign, Json, Provenance};
pub use unexpanded::Unexpanded;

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

    pub fn found(sql: &str) -> Result<Entry<Name>, Unexpanded> {
        let path = Location::from(Self::DIRECTORY).join(format!("query-{}.json", Digested::of(sql.as_bytes())));
        let text = Disk.read_text(&path).map_err(|failed| match failed {
            FileFailure::Missing(_) => Unexpanded::Uncached(path.clone()),
            FileFailure::Failed(_) => Unexpanded::Unread { path: path.clone(), source: failed },
        })?;
        text.decoded::<Json, Entry<Name>>()
            .map_err(|failed| Unexpanded::Unparsed { path: path.clone(), source: failed })
    }
}

impl<Name: Provenance> Provenance for Entry<Name> {
    type Origin = Foreign;
}

impl<Name> Entry<Name> {
    pub fn bound<Bound>(self, given: &[Bound]) -> Result<Entry<Name>, Unexpanded> {
        let Parameters::Right(wanted) = self.describe.parameters;
        (wanted == given.len()).then_some(self).ok_or(Unexpanded::Unbound { wanted, given: given.len() })
    }

    #[must_use]
    pub fn columns(self) -> Vec<Described<Name>> {
        let nullable = self.describe.nullable;
        let columns = self.describe.columns.into_iter().enumerate();
        columns.map(|(at, column)| column.described(nullable.get(at).copied().unwrap_or(Nullable::Possible))).collect()
    }
}
