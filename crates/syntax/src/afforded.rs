use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;
use newtype::{Ours, Wrapping};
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

#[derive(Clone, Debug)]
pub(crate) struct Spanned {
    pub path: Arc<Location>,
    pub start: usize,
    pub end: usize,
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
    spans: BTreeMap<Id, Spanned>,
    fields: BTreeMap<Item, BTreeSet<BTreeSet<Id>>>,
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
        let spans = Afforded::spanning(&owners, &taking);
        let fields = Afforded::holding(resolved);
        Afforded { resolved, owners, stated, taking, spans, fields }
    }

    fn holding(resolved: &'held Resolved) -> BTreeMap<Item, BTreeSet<BTreeSet<Id>>> {
        let declares = resolved.stated(Relation::Declares);
        let held = declares
            .filter_map(|row| resolved.item(row.object).holds(Mark::Held).map(|_held| (row.object, row.subject)));
        let spots: BTreeMap<Id, Id> = held.collect();
        let grown = resolved.stated(Relation::Declares).filter(|row| spots.contains_key(&row.subject));
        let leaves: BTreeMap<Id, Id> = grown.map(|row| (row.object, row.subject)).collect();
        let names = resolved.stated(Relation::Names(Anchor::Known));
        let written = names.filter_map(|row| {
            let spot = leaves.get(&row.subject)?;
            Some(BTreeMap::from([(*spot, BTreeSet::from([row.object]))]))
        });
        let typed: BTreeMap<Id, BTreeSet<Id>> = Measure::total(written);
        let owned = typed.into_iter().filter_map(|(spot, types)| {
            let owner = spots.get(&spot)?;
            Some(BTreeMap::from([(resolved.item(*owner).declared(), BTreeSet::from([types]))]))
        });
        Measure::total(owned)
    }

    fn spanning(owners: &BTreeMap<Id, Vec<Member>>, taking: &BTreeMap<Id, Vec<Taking>>) -> BTreeMap<Id, Spanned> {
        let members = owners.values().flatten();
        members
            .map(|member| {
                let taken = taking.get(&member.method).map_or(&[][..], Vec::as_slice);
                let lines = || taken.iter().map(|held| held.line).chain([member.line]);
                let start = lines().min().unwrap_or(member.line);
                let end = lines().max().unwrap_or(member.line);
                (member.method, Spanned { path: Arc::clone(&member.path), start, end })
            })
            .collect()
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

    pub(crate) fn held(&self, owner: Id) -> impl Iterator<Item = &BTreeSet<Id>> {
        self.fields.get(&self.resolved.item(owner).declared()).into_iter().flatten()
    }

    pub(crate) fn given(&self, method: Id) -> Option<BTreeSet<Id>> {
        let stated = self.stated.get(&method)?;
        let given = stated.taken.iter().find(|(grown, _leaves)| self.gives(**grown).is_some())?;
        Some(given.1.values().flatten().copied().collect())
    }

    pub(crate) fn owners(&self) -> impl Iterator<Item = Owned<'_>> {
        self.owners.iter().map(|(owner, members)| Owned { owner: *owner, members })
    }

    fn worn(&self, grown: Id) -> Option<Id> {
        self.resolved.item(grown).holds(Mark::Coloured).map(|_colour| grown)
    }

    pub(crate) fn shaped(&self, method: Id) -> Shaped<Id> {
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
                .collect::<Vec<Taken<Id>>>()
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

    pub(crate) fn giving(&self, method: Id) -> Option<Id> {
        let stated = self.stated.get(&method)?;
        let given = stated.taken.iter().find(|(grown, _leaves)| self.gives(**grown).is_some())?;
        self.heading(method, *given.0)
    }

    fn gives(&self, grown: Id) -> Option<Id> {
        self.resolved.item(grown).holds(Mark::Returned).map(|_given| grown)
    }

    pub(crate) fn spanned(&self, method: Id) -> Option<&Spanned> {
        self.spans.get(&method)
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
