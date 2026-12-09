use std::collections::BTreeMap;
use std::sync::Arc;

use file_ports::Location;
use newtype::{Newtype, Wrapping};
use pipeline::{Gathered, Measure};

use crate::claims::{Claimed, Item, Line, Read, Relation};

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Id(usize);

#[derive(Debug)]
pub(crate) struct Row {
    pub file: Id,
    pub subject: Id,
    pub relation: Relation,
    pub object: Id,
    pub line: Line,
}

#[derive(Debug)]
pub(crate) struct Filing {
    pub path: Arc<Location>,
    pub read: Read,
    pub krate: String,
    pub compiled: Option<Item>,
}

#[derive(Debug)]
pub(crate) struct Resolved {
    names: Vec<Item>,
    filings: Vec<Filing>,
    rows: Vec<Row>,
    stated: BTreeMap<Relation, Vec<Id>>,
}

impl Resolved {
    pub(crate) fn of(claimed: &Claimed) -> Resolved {
        let mut named: Vec<Item> =
            claimed.files().flat_map(|filed| filed.claims.held().flat_map(Item::both).collect::<Vec<Item>>()).collect();
        named.sort();
        named.dedup();
        let ids: BTreeMap<Item, Id> = named.iter().enumerate().map(|(at, item)| (item.clone(), Id::new(at))).collect();
        let filings: Vec<Filing> = claimed
            .files()
            .map(|filed| Filing {
                path: filed.shown(),
                read: filed.situation(),
                krate: filed.krate().to_owned(),
                compiled: filed.compiled().cloned(),
            })
            .collect();
        let rows: Vec<Row> = claimed
            .files()
            .enumerate()
            .flat_map(|(at, filed)| {
                filed
                    .claims
                    .held()
                    .filter_map(|claim| {
                        let subject = ids.get(&claim.subject).copied()?;
                        let object = ids.get(&claim.object).copied()?;
                        Some(Row { file: Id::new(at), subject, relation: claim.relation, object, line: claim.line })
                    })
                    .collect::<Vec<Row>>()
            })
            .collect();
        let stated = Resolved::stating(&rows);
        Resolved { names: named, filings, rows, stated }
    }

    fn stating(rows: &[Row]) -> BTreeMap<Relation, Vec<Id>> {
        let keyed = rows
            .iter()
            .enumerate()
            .map(|(at, row)| BTreeMap::from([(row.relation.keyed(), Gathered::from_iter([Id::new(at)]))]));
        let gathered: BTreeMap<Relation, Gathered<Id>> = Measure::total(keyed);
        gathered.into_iter().map(|(relation, held)| (relation, held.into_iter().collect())).collect()
    }

    pub(crate) fn stated(&self, relation: Relation) -> impl Iterator<Item = &Row> {
        let found = self.stated.get(&relation.keyed());
        found.into_iter().flatten().filter_map(|at| self.rows.get(*at.inner()))
    }

    pub(crate) fn item(&self, id: Id) -> &Item {
        let known = self.names.get(*id.inner());
        known.unwrap_or_else(|| unreachable!("every id names an item the graph read"))
    }

    pub(crate) fn filing(&self, file: Id) -> &Filing {
        let known = self.filings.get(*file.inner());
        known.unwrap_or_else(|| unreachable!("every row names a file the graph read"))
    }
}
