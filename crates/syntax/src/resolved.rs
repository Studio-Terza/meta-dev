use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::sync::Arc;

use file_ports::Location;
use json_derive::Ours;
use newtype_derive::Newtype;
use pipeline::Measure;
use rayon::join;
use rayon::prelude::*;

use crate::claims::{Anchor, Claim, Filed, Item, Kind, Mark, Place, Relation, Trim};
use crate::finding::Line;
use crate::resolving::Resolving;
use crate::spent::{Spent, Stage};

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
    pub place: Place,
    pub krate: Item,
    pub compiled: Option<Item>,
}

#[derive(Debug)]
struct Stated {
    claims: Vec<Claim>,
    named: Vec<Item>,
}

#[derive(Debug)]
pub(crate) struct Resolved {
    names: Vec<Item>,
    filings: Vec<Filing>,
    rows: Vec<Row>,
    affordances: Affordances,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Member {
    pub method: Id,
    pub file: Id,
    pub line: Line,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Owned<'held> {
    pub owner: Id,
    pub members: &'held Vec<Member>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Taking {
    pub taken: Id,
    pub file: Id,
    pub line: Line,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Leafed<Held> {
    marks: Vec<Mark>,
    held: BTreeSet<Held>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Taken<Held> {
    marks: Vec<Mark>,
    leaves: Vec<Leafed<Held>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Shaped<Held> {
    borne: BTreeSet<Held>,
    taken: Vec<Taken<Held>>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Edge {
    borne: BTreeSet<Id>,
    taken: BTreeMap<Id, BTreeMap<Id, BTreeSet<Id>>>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Edges(BTreeMap<Id, Edge>);

#[derive(newtype_derive::Measure, Debug, Default)]
struct Fields(BTreeMap<Item, BTreeSet<BTreeSet<Id>>>);

#[derive(Debug, Default)]
struct Affordances {
    owners: BTreeMap<Id, Vec<Member>>,
    edges: Edges,
    taking: BTreeMap<Id, Vec<Taking>>,
    fields: Fields,
}

impl Filing {
    pub(crate) fn of(filed: &Filed<'_>) -> Filing {
        Filing { path: filed.shown(), place: filed.place(), krate: filed.krate(), compiled: filed.compiled().cloned() }
    }
}

impl Stated {
    fn of(claims: Vec<Claim>) -> Stated {
        let mut ends: Vec<&Item> = claims.iter().flat_map(|claim| [&claim.subject, &claim.object]).collect();
        ends.sort_unstable();
        ends.dedup();
        let named = ends.into_iter().cloned().collect();
        Stated { claims, named }
    }

    fn rows(&self, file: Id, every: &[&Item]) -> impl Iterator<Item = Row> {
        let ids: Vec<Id> = self.named.iter().map(|item| Stated::id(every, &item)).collect();
        self.claims.iter().map(move |claim| {
            let [subject, object] = [&claim.subject, &claim.object].map(|item| {
                let own: Id = Stated::id(&self.named, item);
                ids.get(own.0).copied().unwrap_or_else(|| unreachable!("a file numbers each item it names"))
            });
            Row { relation: claim.relation, file, subject, object, line: claim.line }
        })
    }

    fn id<Known: Ord>(sorted: &[Known], known: &Known) -> Id {
        match sorted.binary_search(known) {
            Ok(at) => Id::new(at),
            Err(_unknown) => unreachable!("every item a row names was interned from that row"),
        }
    }
}

impl Affordances {
    fn of(resolved: &Resolved) -> Affordances {
        let declares = || resolved.stated(Relation::Declares);
        let affording = declares().filter(|row| {
            let owner = resolved.item(row.subject).kinded(Kind::Type).and_then(Item::under);
            owner.and(resolved.item(row.object).kinded(Kind::Term)).is_some()
        });
        let members = affording.map(|row| {
            let held = Member { method: row.object, file: row.file, line: row.line };
            BTreeMap::from([(row.subject, vec![held])])
        });
        let (owners, fields): (BTreeMap<Id, Vec<Member>>, Fields) =
            join(|| Measure::total(members), || Fields::of(resolved));
        let methods: BTreeSet<Id> = owners.values().flatten().map(|member| member.method).collect();
        let grown: Vec<&Row> =
            declares().filter(|row| resolved.item(row.subject).kinded(Kind::Type).is_none()).collect();
        let parameters = grown.iter().filter(|row| methods.contains(&row.subject)).filter_map(|row| {
            let taken = resolved.item(row.object).marks().is_empty().then_some(row.object)?;
            Some(BTreeMap::from([(row.subject, vec![Taking { taken, file: row.file, line: row.line }])]))
        });
        let (taking, edges) = join(|| Measure::total(parameters), || Edges::of(resolved, &grown, &methods));
        Affordances { owners, edges, taking, fields }
    }
}

impl Edges {
    fn of(resolved: &Resolved, grown: &[&Row], methods: &BTreeSet<Id>) -> Edges {
        let within: BTreeMap<Id, Id> = grown.iter().map(|row| (row.object, row.subject)).collect();
        let holds = resolved.stated(Relation::Holds);
        let borne = holds.filter(|row| methods.contains(&row.subject)).map(|row| {
            let held = Edge { borne: BTreeSet::from([row.object]), ..Edge::default() };
            Edges(BTreeMap::from([(row.subject, held)]))
        });
        let names = resolved.stated(Relation::Names(Anchor::Known));
        let written = names.filter_map(|row| {
            let spot = within.get(&row.subject).copied()?;
            let method = within.get(&spot).copied()?;
            let leaves = BTreeMap::from([(row.subject, BTreeSet::from([row.object]))]);
            let taken = Edge { taken: BTreeMap::from([(spot, leaves)]), ..Edge::default() };
            Some(Edges(BTreeMap::from([(method, taken)])))
        });
        Measure::total(borne.chain(written))
    }
}

impl Fields {
    fn of(resolved: &Resolved) -> Fields {
        let declares = || resolved.stated(Relation::Declares);
        let held = declares()
            .filter_map(|row| resolved.item(row.object).holds(Mark::Held).map(|_held| (row.object, row.subject)));
        let spots: BTreeMap<Id, Id> = held.collect();
        let grown = declares().filter(|row| spots.contains_key(&row.subject));
        let leaves: BTreeMap<Id, Id> = grown.map(|row| (row.object, row.subject)).collect();
        let written = resolved.stated(Relation::Names(Anchor::Known)).filter_map(|row| {
            let spot = leaves.get(&row.subject)?;
            Some(BTreeMap::from([(*spot, BTreeSet::from([row.object]))]))
        });
        let typed: BTreeMap<Id, BTreeSet<Id>> = Measure::total(written);
        Measure::total(typed.into_iter().filter_map(|(spot, types)| {
            let owner = resolved.item(*spots.get(&spot)?).trimmed(Trim::Declared);
            Some(Fields(BTreeMap::from([(owner, BTreeSet::from([types]))])))
        }))
    }
}

impl Edge {
    fn grown(&self, graph: &Resolved, mark: Mark) -> Option<Id> {
        self.taken.keys().copied().find(|grown| graph.item(*grown).holds(mark).is_some())
    }

    fn heading(&self, taken: Id) -> Option<Id> {
        self.taken.get(&taken)?.values().next()?.iter().next().copied()
    }

    fn leaves(&self, taken: Id) -> impl Iterator<Item = Id> {
        self.taken.get(&taken).into_iter().flat_map(BTreeMap::values).flatten().copied()
    }
}

impl Resolved {
    pub(crate) fn of(files: &[Filed<'_>], resolving: &Resolving, spent: &mut Spent) -> Resolved {
        let filings: Vec<Filing> = files.iter().map(Filing::of).collect();
        let stated: Vec<Stated> = spent.timed(Stage::Resolve, || {
            let claimed = files.par_iter().map(|filed| Stated::of(resolving.stated(filed)));
            claimed.collect()
        });
        let read = spent.timed(Stage::Intern, || {
            let mut held: Vec<&Item> = stated.par_iter().flat_map_iter(|one| &one.named).collect();
            held.par_sort_unstable();
            held.dedup();
            let interned = stated.par_iter().enumerate().flat_map_iter(|(at, one)| one.rows(Id::new(at), &held));
            let mut rows: Vec<Row> = interned.collect();
            let names: Vec<Item> = held.into_iter().cloned().collect();
            rows.par_sort_unstable();
            rows.dedup();
            Resolved { names, filings, rows, affordances: Affordances::default() }
        });
        let affordances = spent.timed(Stage::Afford, || Affordances::of(&read));
        Resolved { affordances, ..read }
    }

    pub(crate) fn stated(&self, relation: Relation) -> impl Iterator<Item = &Row> {
        let wanted = relation.keyed();
        let first = self.rows.partition_point(|row| row.relation.keyed() < wanted);
        let past = self.rows.partition_point(|row| row.relation.keyed() <= wanted);
        self.rows.get(first..past).into_iter().flatten()
    }

    pub(crate) fn item(&self, id: Id) -> &Item {
        let known = self.names.get(id.0);
        known.unwrap_or_else(|| unreachable!("every id names an item the graph read"))
    }

    pub(crate) fn read(&self) -> impl Iterator<Item = &Arc<Location>> {
        self.filings.iter().map(|filing| &filing.path)
    }

    pub(crate) fn filing(&self, file: Id) -> &Filing {
        let known = self.filings.get(file.0);
        known.unwrap_or_else(|| unreachable!("every row names a file the graph read"))
    }

    pub(crate) fn owners(&self) -> impl Iterator<Item = Owned<'_>> {
        self.affordances.owners.iter().map(|(owner, members)| Owned { owner: *owner, members })
    }

    pub(crate) fn held(&self, owner: Id) -> impl Iterator<Item = &BTreeSet<Id>> {
        self.affordances.fields.0.get(&self.item(owner).trimmed(Trim::Declared)).into_iter().flatten()
    }

    pub(crate) fn given(&self, method: Id) -> Option<BTreeSet<Id>> {
        let edge = self.affordances.edges.0.get(&method)?;
        edge.grown(self, Mark::Returned).map(|grown| edge.leaves(grown).collect())
    }

    pub(crate) fn giving(&self, method: Id) -> Option<Id> {
        let edge = self.affordances.edges.0.get(&method)?;
        edge.grown(self, Mark::Returned).and_then(|grown| edge.heading(grown))
    }

    pub(crate) fn colour(&self, method: Id) -> Option<Vec<Id>> {
        let edge = self.affordances.edges.0.get(&method)?;
        edge.grown(self, Mark::Coloured).map(|grown| edge.leaves(grown).collect())
    }

    pub(crate) fn shaped(&self, method: Id) -> Shaped<Id> {
        let stated = self.affordances.edges.0.get(&method);
        let taken = stated.map_or_default(|edge| {
            let shown = edge.taken.iter().filter(|(grown, _leaves)| self.item(**grown).holds(Mark::Coloured).is_none());
            shown
                .map(|(grown, leaves)| Taken {
                    marks: self.item(*grown).marks(),
                    leaves: leaves
                        .iter()
                        .map(|(leaf, types)| Leafed { marks: self.item(*leaf).marks(), held: types.clone() })
                        .collect(),
                })
                .collect::<Vec<Taken<Id>>>()
        });
        let borne = stated.map_or_default(|edge| edge.borne.clone());
        Shaped { borne, taken }
    }

    pub(crate) fn worn(&self, method: Id) -> Option<&Item> {
        let colour = self.colour(method)?;
        colour.first().map(|held| self.item(*held))
    }

    pub(crate) fn receiver(&self, method: Id) -> Option<Mark> {
        let borne = self.affordances.edges.0.get(&method)?.borne.iter().next()?;
        self.item(*borne).sole()
    }

    pub(crate) fn taking(&self, method: Id) -> impl Iterator<Item = &Taking> {
        self.affordances.taking.get(&method).into_iter().flatten()
    }

    pub(crate) fn heading(&self, method: Id, taken: Id) -> Option<Id> {
        self.affordances.edges.0.get(&method)?.heading(taken)
    }

    pub(crate) fn spanned(&self, member: &Member) -> RangeInclusive<Line> {
        let lines = || self.taking(member.method).map(|held| held.line).chain([member.line]);
        lines().min().unwrap_or(member.line)..=lines().max().unwrap_or(member.line)
    }
}

impl<Held: Ord> Shaped<Held> {
    pub(crate) fn mapped<Other: Ord>(&self, roled: &impl Fn(&Held) -> Other) -> Shaped<Other> {
        let borne = self.borne.iter().map(roled).collect();
        Shaped { borne, taken: self.taken.iter().map(|taken| taken.mapped(roled)).collect() }
    }

    pub(crate) fn held(&self) -> impl Iterator<Item = &Held> {
        let leaves = self.taken.iter().flat_map(|taken| taken.leaves.iter());
        self.borne.iter().chain(leaves.flat_map(|leaf| leaf.held.iter()))
    }
}

impl<Held: Ord> Taken<Held> {
    fn mapped<Other: Ord>(&self, roled: &impl Fn(&Held) -> Other) -> Taken<Other> {
        let leaves = self.leaves.iter().map(|leaf| leaf.mapped(roled)).collect();
        Taken { marks: self.marks.clone(), leaves }
    }
}

impl<Held: Ord> Leafed<Held> {
    fn mapped<Other: Ord>(&self, roled: &impl Fn(&Held) -> Other) -> Leafed<Other> {
        Leafed { marks: self.marks.clone(), held: self.held.iter().map(roled).collect() }
    }
}
