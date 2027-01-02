use file_ports::{FileFailure, Location};
use json_ports::JsonFailure;

#[derive(Debug, thiserror::Error)]
pub enum Unexpanded {
    #[error("cannot read the cached query {0}; regenerate the query cache with design lint --record-queries")]
    Unread(#[from] FileFailure),
    #[error("cannot parse the cached query {}: {source}", path.display())]
    Unparsed { path: Location, source: JsonFailure },
    #[error("the query takes {wanted} parameters but {given} are bound")]
    Unbound { wanted: usize, given: usize },
    #[error("column {0} is described with a type no column is stored as")]
    Unmapped(String),
    #[error("column {name} is not named as a field is; name it with AS: {source}")]
    Unnamed { name: String, source: syn::Error },
}
