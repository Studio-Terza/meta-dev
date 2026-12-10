use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;
use newtype::Wrapping;
use pipeline::Measure;

use crate::claims::{Anchor, Item, Kind, Mark, Relation};
use crate::resolved::{Id, Resolved, Row};

#[derive(Clone, Debug)]
pub(crate) struct Member {
    pub method: Id,
    pub path: Arc<Location>,
    pub line: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Owned<'held> {
    pub owner: Id,
    pub members: &'held Vec<Member>,
}

#[derive(Clone, Debug)]
pub(crate) struct Taking {
    pub taken: Id,
    pub path: Arc<Location>,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Leafed {
    marks: Vec<Mark>,
    held: BTreeSet<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Taken {
    marks: Vec<Mark>,
    leaves: Vec<Leafed>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Shaped {
    borne: BTreeSet<Id>,
    taken: Vec<Taken>,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Stated {
        borne: BTreeSet<Id>,
        taken: BTreeMap<Id, BTreeMap<Id, BTreeSet<Id>>>,
    }
}

#[derive(Debug)]
pub(crate) struct Afforded<'held> {
    resolved: &'held Resolved,
    owners: BTreeMap<Id, Vec<Member>>,
    stated: BTreeMap<Id, Stated>,
    taking: BTreeMap<Id, Vec<Taking>>,
}

impl<'held> Afforded<'held> {
    pub(crate) fn of(resolved: &'held Resolved) -> Afforded<'held> {
        let members = Afforded::affording(resolved).map(|row| {
            let path = Arc::clone(&resolved.filing(row.file).path);
            let held = Member { method: row.object, path, line: *row.line.inner() };
            BTreeMap::from([(row.subject, vec![held])])
        });
        let owners: BTreeMap<Id, Vec<Member>> = Measure::total(members);
        let methods: BTreeSet<Id> = owners.values().flatten().map(|member| member.method).collect();
        let declares = resolved.stated(Relation::Declares);
        let grown = declares.filter(|row| resolved.item(row.subject).kinded(Kind::Type).is_none());
        let held: Vec<&Row> = grown.collect();
        let within: BTreeMap<Id, Id> = held.iter().map(|row| (row.object, row.subject)).collect();
        let parameters = held.iter().filter(|row| methods.contains(&row.subject)).filter_map(|row| {
            let unmarked = resolved.item(row.object).marks().is_empty().then_some(row.object)?;
            let path = Arc::clone(&resolved.filing(row.file).path);
            let taking = Taking { taken: unmarked, path, line: *row.line.inner() };
            Some(BTreeMap::from([(row.subject, vec![taking])]))
        });
        let taking: BTreeMap<Id, Vec<Taking>> = Measure::total(parameters);
        let stated = Afforded::stating(resolved, &within, &methods);
        Afforded { resolved, owners, stated, taking }
    }

    fn affording(resolved: &'held Resolved) -> impl Iterator<Item = &'held Row> {
        let declares = resolved.stated(Relation::Declares);
        declares.filter(move |row| {
            let owner = resolved.item(row.subject).kinded(Kind::Type).and_then(Item::under);
            owner.and(resolved.item(row.object).kinded(Kind::Term)).is_some()
        })
    }

    fn stating(resolved: &'held Resolved, within: &BTreeMap<Id, Id>, methods: &BTreeSet<Id>) -> BTreeMap<Id, Stated> {
        let holds = resolved.stated(Relation::Holds);
        let borne = holds.filter(|row| methods.contains(&row.subject)).map(|row| {
            let held = Stated { borne: BTreeSet::from([row.object]), ..Stated::default() };
            BTreeMap::from([(row.subject, held)])
        });
        let names = resolved.stated(Relation::Names(Anchor::Known));
        let written = names.filter_map(|row| {
            let grown = within.get(&row.subject).copied()?;
            let method = within.get(&grown).copied()?;
            let leaves = BTreeMap::from([(row.subject, BTreeSet::from([row.object]))]);
            let taken = Stated { taken: BTreeMap::from([(grown, leaves)]), ..Stated::default() };
            Some(BTreeMap::from([(method, taken)]))
        });
        Measure::total(borne.chain(written))
    }

    pub(crate) fn resolved(&self) -> &'held Resolved {
        self.resolved
    }

    pub(crate) fn owners(&self) -> impl Iterator<Item = Owned<'_>> {
        self.owners.iter().map(|(owner, members)| Owned { owner: *owner, members })
    }

    fn worn(&self, grown: Id) -> Option<Id> {
        self.resolved.item(grown).holds(Mark::Coloured).map(|_colour| grown)
    }

    pub(crate) fn shaped(&self, method: Id) -> Shaped {
        let stated = self.stated.get(&method);
        let taken = stated.map_or_default(|edge| {
            let shown = edge.taken.iter().filter(|(grown, _leaves)| self.worn(**grown).is_none());
            shown
                .map(|(grown, leaves)| Taken {
                    marks: self.resolved.item(*grown).marks(),
                    leaves: leaves
                        .iter()
                        .map(|(leaf, types)| Leafed { marks: self.resolved.item(*leaf).marks(), held: types.clone() })
                        .collect(),
                })
                .collect::<Vec<Taken>>()
        });
        let borne = stated.map_or_default(|edge| edge.borne.clone());
        Shaped { borne, taken }
    }

    pub(crate) fn colour(&self, method: Id) -> Option<Vec<Id>> {
        let stated = self.stated.get(&method)?;
        let worn = stated.taken.iter().find(|(grown, _leaves)| self.worn(**grown).is_some());
        worn.map(|(_grown, leaves)| leaves.values().flatten().copied().collect())
    }

    pub(crate) fn shown(&self, method: Id) -> Option<&'held Item> {
        let colour = self.colour(method)?;
        colour.first().map(|held| self.resolved.item(*held))
    }

    pub(crate) fn borne(&self, method: Id) -> Option<&'held Item> {
        let stated = self.stated.get(&method)?;
        stated.borne.iter().next().map(|held| self.resolved.item(*held))
    }

    pub(crate) fn taking(&self, method: Id) -> impl Iterator<Item = &Taking> {
        self.taking.get(&method).into_iter().flatten()
    }

    pub(crate) fn heading(&self, method: Id, taken: Id) -> Option<Id> {
        let stated = self.stated.get(&method)?;
        let leaves = stated.taken.get(&taken)?;
        let head = leaves.values().next()?;
        head.iter().next().copied()
    }
}
