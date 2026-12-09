use std::sync::Arc;

use file_ports::Location;
use newtype::{Newtype, Wrapping};
use rayon::prelude::*;

use crate::claims::{Claim, Claimed, Filed, Item, Line, Read, Relation};

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Id(usize);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Row {
    pub relation: Relation,
    pub file: Id,
    pub subject: Id,
    pub object: Id,
    pub line: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Keyed {
    relation: Relation,
    file: Id,
    subject: Id,
    object: Id,
    line: Line,
}

#[derive(Debug)]
pub(crate) struct Filing {
    pub path: Arc<Location>,
    pub read: Read,
    pub krate: String,
    pub compiled: Option<Item>,
}

#[derive(Debug)]
pub(crate) struct Resolved<'held> {
    names: Vec<&'held Item>,
    filings: Vec<Filing>,
    rows: Vec<Row>,
}

impl<'held> Resolved<'held> {
    pub(crate) fn of(claimed: &'held Claimed) -> Resolved<'held> {
        let mut names: Vec<&Item> =
            claimed.files().flat_map(|filed| filed.claims.held().flat_map(Claim::both)).collect();
        names.par_sort_unstable();
        names.dedup();
        let filings: Vec<Filing> = claimed
            .files()
            .map(|filed| Filing {
                path: filed.shown(),
                read: filed.situation(),
                krate: filed.krate().to_owned(),
                compiled: filed.compiled().cloned(),
            })
            .collect();
        let files: Vec<Filed<'held>> = claimed.files().collect();
        let mut rows: Vec<Row> = files
            .par_iter()
            .enumerate()
            .flat_map_iter(|(at, filed)| {
                filed
                    .claims
                    .held()
                    .filter_map(|claim| {
                        let subject = Resolved::id(&names, &claim.subject)?;
                        let object = Resolved::id(&names, &claim.object)?;
                        Some(Row { relation: claim.relation, file: Id::new(at), subject, object, line: claim.line })
                    })
                    .collect::<Vec<Row>>()
            })
            .collect();
        rows.par_sort_unstable_by_key(Resolved::keyed);
        rows.dedup();
        Resolved { names, filings, rows }
    }

    fn keyed(row: &Row) -> Keyed {
        let Row { relation, file, subject, object, line } = *row;
        Keyed { relation: relation.keyed(), file, subject, object, line }
    }

    fn id(names: &[&Item], item: &Item) -> Option<Id> {
        match names.binary_search(&item) {
            Ok(at) => Some(Id::new(at)),
            Err(_unknown) => None,
        }
    }

    pub(crate) fn stated(&self, relation: Relation) -> impl Iterator<Item = &Row> {
        let wanted = relation.keyed();
        let first = self.rows.partition_point(|row| row.relation.keyed() < wanted);
        let past = self.rows.partition_point(|row| row.relation.keyed() <= wanted);
        self.rows.get(first..past).into_iter().flatten()
    }

    pub(crate) fn item(&self, id: Id) -> &'held Item {
        let known = self.names.get(*id.inner()).copied();
        known.unwrap_or_else(|| unreachable!("every id names an item the graph read"))
    }

    pub(crate) fn filing(&self, file: Id) -> &Filing {
        let known = self.filings.get(*file.inner());
        known.unwrap_or_else(|| unreachable!("every row names a file the graph read"))
    }
}
