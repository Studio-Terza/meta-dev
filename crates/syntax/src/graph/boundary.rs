use std::collections::BTreeMap;

use file_ports::{Bytes, Location};
use newtype::{Newtype, Wrapping};
use protobuf::Message;
use scip::types::Index;

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Named(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Spot {
    line: Line,
    column: Column,
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Line(i32);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Column(i32);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Symbol {
    spelled: Named,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Resolved {
    at: BTreeMap<Spot, Symbol>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Graphed {
    files: BTreeMap<Named, Resolved>,
}

#[derive(Debug)]
pub struct Indexed;

#[derive(Debug)]
struct Filed {
    file: Named,
    resolved: Resolved,
}

#[derive(Debug)]
struct Found {
    spot: Spot,
    symbol: Symbol,
}

#[derive(derive::Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "rust-analyzer", words("scip", ".", "--output", written.display()), timeout = 600, answer = ran)]
pub struct Exported {
    pub written: Location,
    pub directory: Location,
}

#[derive(Debug, thiserror::Error)]
#[error("the index does not read as SCIP: {0}")]
pub struct Unread(String);

impl Indexed {
    pub fn read(bytes: &Bytes) -> Result<Graphed, Unread> {
        let index = Index::parse_from_bytes(bytes.read()).map_err(|failed| Unread(failed.to_string()))?;
        let files = index.documents.iter().map(Indexed::document).map(|filed| (filed.file, filed.resolved)).collect();
        Ok(Graphed { files })
    }

    fn document(document: &scip::types::Document) -> Filed {
        let found = document.occurrences.iter().filter_map(Indexed::occurrence);
        let at = found.map(|resolved| (resolved.spot, resolved.symbol)).collect();
        Filed { file: Named::new(document.relative_path.clone()), resolved: Resolved { at } }
    }

    fn occurrence(occurrence: &scip::types::Occurrence) -> Option<Found> {
        let [line, column] = [occurrence.range.first(), occurrence.range.get(1)];
        let spot = Spot { line: Line::new(*line?), column: Column::new(*column?) };
        Some(Found { spot, symbol: Symbol { spelled: Named::new(occurrence.symbol.clone()) } })
    }
}

impl Graphed {
    #[must_use]
    pub fn joined(self, cached: Graphed) -> Graphed {
        let mut files = cached.files;
        files.extend(self.files);
        Graphed { files }
    }

    #[must_use]
    pub fn kept(&self, files: &[Location]) -> Graphed {
        let named: Vec<Named> = files.iter().map(|file| Named::new(file.display().to_string())).collect();
        let held = self.files.iter().filter(|(file, _resolved)| named.contains(file));
        Graphed { files: held.map(|(file, resolved)| (file.clone(), resolved.clone())).collect() }
    }

    #[must_use]
    pub fn files(&self) -> Vec<Location> {
        self.files.keys().map(|named| Location::from(named.inner().as_str())).collect()
    }

    #[must_use]
    pub fn resolved(&self, file: &Location, spot: Spot) -> Option<&Symbol> {
        self.files.get(&Named::new(file.display().to_string()))?.at.get(&spot)
    }
}

impl Spot {
    #[must_use]
    pub fn at(line: i32, column: i32) -> Spot {
        Spot { line: Line::new(line), column: Column::new(column) }
    }
}

impl Symbol {
    #[must_use]
    pub fn spelled(&self) -> &str {
        self.spelled.inner()
    }
}
