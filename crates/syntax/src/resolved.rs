use std::collections::BTreeMap;
use std::iter;
use std::sync::Arc;

use file_ports::Location;
use newtype::{Newtype, Wrapping};
use rayon::prelude::*;

use crate::claims::{Anchor, Claim, Claimed, Filed, Grain, Item, Line, Read, Relation, Written};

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

#[derive(Debug)]
pub(crate) struct Filing {
    pub path: Arc<Location>,
    pub read: Read,
    pub krate: String,
    pub compiled: Option<Item>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Keying {
    krate: Item,
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Scoping {
    file: String,
    name: String,
}

#[derive(Debug, Default)]
struct Crated(BTreeMap<Keying, Written>);

#[derive(Debug, Default)]
struct Scoped(BTreeMap<Scoping, Written>);

#[derive(Debug, Default)]
struct Bindings {
    crated: Crated,
    scoped: Scoped,
}

#[derive(Clone, Debug)]
struct Scope {
    krate: Item,
    root: Option<String>,
    file: String,
}

#[derive(Debug)]
struct Stating {
    relation: Relation,
    file: Id,
    subject: Item,
    object: Item,
    line: Line,
}

#[derive(Debug)]
pub(crate) struct Resolved {
    names: Vec<Item>,
    filings: Vec<Filing>,
    rows: Vec<Row>,
}

impl Crated {
    fn bound(&self, scope: &Scope, written: &Written) -> Option<Written> {
        let root = scope.root.clone()?;
        let keyed: Vec<String> = [root].into_iter().chain(written.names.iter().cloned()).collect();
        let lengths = (1..=keyed.len()).rev();
        lengths.filter_map(|length| keyed.get(..length).zip(keyed.get(length..))).find_map(|(prefix, tail)| {
            let keying = Keying { krate: scope.krate.clone(), names: prefix.to_vec() };
            self.0.get(&keying).map(|reached| reached.longer(tail))
        })
    }

    fn depth(&self) -> usize {
        self.0.len()
    }
}

impl Scoped {
    fn bound(&self, scope: &Scope, written: &Written) -> Option<Written> {
        let (first, tail) = written.names.split_first()?;
        let scoping = Scoping { file: scope.file.clone(), name: first.clone() };
        self.0.get(&scoping).map(|reached| reached.longer(tail))
    }
}

impl Bindings {
    fn of(claimed: &Claimed) -> Bindings {
        let held = claimed.files().flat_map(|filed| {
            let file = filed.file.inner().clone();
            filed.claims.stated(Relation::Binds(Anchor::Rooted)).filter_map(move |claim| {
                let anchor = claim.relation.anchor()?;
                let reached = Written::of(claim.object.spelled(Grain::Whole), anchor);
                let alias = &claim.subject;
                let keying = Keying { krate: alias.crated(Grain::Whole), names: alias.spelled(Grain::Whole) };
                let scoping = Scoping { file: file.clone(), name: alias.shown().to_owned() };
                Some((keying, scoping, reached))
            })
        });
        let bound: Vec<(Keying, Scoping, Written)> = held.collect();
        let crated = bound.iter().map(|(keying, _scoping, reached)| (keying.clone(), reached.clone())).collect();
        let scoped = bound.iter().map(|(_keying, scoping, reached)| (scoping.clone(), reached.clone())).collect();
        Bindings { crated: Crated(crated), scoped: Scoped(scoped) }
    }

    fn canonical(&self, scope: &Scope, written: Written) -> Written {
        let steps = iter::successors(Some(written), |current| {
            let reached = match current.anchor {
                Anchor::Rooted => self.crated.bound(scope, current),
                Anchor::Below => self.scoped.bound(scope, current),
                Anchor::Known => None,
            };
            reached.filter(|found| found != current)
        });
        let walked = steps.take(self.crated.depth() + 1).last();
        walked.unwrap_or_else(|| unreachable!("resolving a written path keeps the path it started from"))
    }
}

impl Stating {
    fn of(bindings: &Bindings, scope: &Scope, file: Id, claim: &Claim) -> Stating {
        let anchored = claim.relation.anchor().filter(|_written| claim.subject.sibling(&claim.object).is_some());
        let stated = claim.object.spelled(Grain::Whole);
        let resolved = anchored.map(|anchor| bindings.canonical(scope, Written::of(stated.clone(), anchor)));
        let (object, relation) = resolved.filter(|written| written.names != stated).map_or_else(
            || (claim.object.clone(), claim.relation),
            |written| (claim.object.renamed(&written.names), claim.relation.anchoring(written.anchor)),
        );
        Stating { relation, file, subject: claim.subject.clone(), object, line: claim.line }
    }

    fn both(&self) -> [&Item; 2] {
        [&self.subject, &self.object]
    }
}

impl Scope {
    fn of(filed: &Filed<'_>, claim: &Claim) -> Scope {
        let root = claim.subject.spelled(Grain::Whole).first().cloned();
        let krate = claim.subject.crated(Grain::Whole);
        Scope { krate, root, file: filed.file.inner().clone() }
    }
}

impl Resolved {
    pub(crate) fn of(claimed: &Claimed) -> Resolved {
        let bindings = Bindings::of(claimed);
        let filings: Vec<Filing> = claimed
            .files()
            .map(|filed| Filing {
                path: filed.shown(),
                read: filed.situation(),
                krate: filed.krate().to_owned(),
                compiled: filed.compiled().cloned(),
            })
            .collect();
        let files: Vec<Filed<'_>> = claimed.files().collect();
        let stated: Vec<Stating> = files
            .par_iter()
            .enumerate()
            .flat_map_iter(|(at, filed)| {
                filed
                    .claims
                    .held()
                    .map(|claim| Stating::of(&bindings, &Scope::of(filed, claim), Id::new(at), claim))
                    .collect::<Vec<Stating>>()
            })
            .collect();
        let mut names: Vec<Item> = stated.iter().flat_map(Stating::both).cloned().collect();
        names.par_sort_unstable();
        names.dedup();
        let mut rows: Vec<Row> = stated
            .par_iter()
            .filter_map(|stating| {
                let subject = Resolved::id(&names, &stating.subject)?;
                let object = Resolved::id(&names, &stating.object)?;
                Some(Row { relation: stating.relation, file: stating.file, subject, object, line: stating.line })
            })
            .collect();
        rows.par_sort_unstable();
        rows.dedup();
        Resolved { names, filings, rows }
    }

    fn id(names: &[Item], item: &Item) -> Option<Id> {
        match names.binary_search(item) {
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

    pub(crate) fn item(&self, id: Id) -> &Item {
        let known = self.names.get(*id.inner());
        known.unwrap_or_else(|| unreachable!("every id names an item the graph read"))
    }

    pub(crate) fn filing(&self, file: Id) -> &Filing {
        let known = self.filings.get(*file.inner());
        known.unwrap_or_else(|| unreachable!("every row names a file the graph read"))
    }
}
