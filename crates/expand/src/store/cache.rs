use digest_ports::Digested;
use file_ports::{FileFailure, Files, Location, Text};
use json_ports::{Json, JsonFailure, Switch};

use crate::named::Named;

#[derive(Debug, serde::Deserialize)]
pub(crate) struct Entry {
    describe: Describe,
}

#[derive(Debug, serde::Deserialize)]
struct Describe {
    columns: Vec<Column>,
    parameters: Parameters,
    nullable: Vec<Nullable>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
enum Parameters {
    Right(Bound),
}

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(transparent)]
pub(crate) struct Bound(usize);

#[derive(Debug, serde::Deserialize)]
struct Column {
    name: Text,
    type_info: Storage,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(from = "Option<Switch>")]
pub(crate) enum Nullable {
    Never,
    Possible,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub(crate) enum Storage {
    Integer,
    Text,
    #[serde(other)]
    Unmapped,
}

#[derive(Debug)]
pub(crate) struct Described {
    pub name: Text,
    pub storage: Storage,
    pub nullable: Nullable,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum Unexpanded {
    #[error("no {0} in any .sqlx above this crate; regenerate the query cache with design lint --record-queries")]
    Uncached(Location),
    #[error("cannot read the cached query {path}: {source}")]
    Unread { path: Location, source: FileFailure },
    #[error("cannot parse the cached query {path}: {source}")]
    Unparsed { path: Location, source: JsonFailure },
    #[error("the query takes {wanted} parameters but {given} are bound")]
    Unbound { wanted: Bound, given: Bound },
}

impl Entry {
    pub(crate) fn found(sql: &Text, files: &impl Files, base: &Location) -> Result<Entry, Unexpanded> {
        let path = base.join(format!(".sqlx/query-{}.json", Digested::of(sql)));
        let text = files.read_text(&path).map_err(|failed| match failed {
            FileFailure::Missing(_) => Unexpanded::Uncached(path.clone()),
            FileFailure::Failed(_) => Unexpanded::Unread { path: path.clone(), source: failed },
        })?;
        Json::read(&text).map_err(|failed| Unexpanded::Unparsed { path, source: failed })
    }

    pub(crate) fn columns(self, given: Bound) -> Result<Vec<Described>, Unexpanded> {
        let Describe { columns, parameters: Parameters::Right(wanted), nullable } = self.describe;
        let described = columns.into_iter().enumerate().map(|(at, Column { name, type_info })| Described {
            name,
            storage: type_info,
            nullable: nullable.get(at).copied().unwrap_or(Nullable::Possible),
        });
        if wanted == given { Ok(described.collect()) } else { Err(Unexpanded::Unbound { wanted, given }) }
    }
}

impl From<&[Named]> for Bound {
    fn from(names: &[Named]) -> Bound {
        Bound(names.len())
    }
}

impl From<Option<Switch>> for Nullable {
    fn from(described: Option<Switch>) -> Nullable {
        match described {
            Some(Switch::Off) => Nullable::Never,
            Some(Switch::On) | None => Nullable::Possible,
        }
    }
}
