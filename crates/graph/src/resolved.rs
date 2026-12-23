use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::RangeInclusive;
use std::sync::Arc;

use file_ports::Text;
use json_derive::Ours;
use newtype_derive::Newtype;
use number_ports::Count;
use pipeline::Measure;
use thread_ports::{Spread, Threads};
use variant_ports::Enumerated;

use crate::claims::{Anchor, Claim, Grain, Item, Kind, Mark, Relation, Step, Trim};
use crate::heard::{Filing, Heard};
use crate::line::Line;
use crate::resolving::Resolving;
use crate::spent::{Spent, Stage};
use crate::standard::Standard;

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(Count);

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Queries(pub BTreeSet<Text>);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Row {
    pub relation: Relation,
    pub file: Id,
    pub subject: Id,
    pub object: Id,
    pub line: Line,
}

#[derive(Debug)]
struct Stated {
    claims: Vec<Claim>,
    named: Vec<Item>,
}

#[derive(Debug)]
pub struct Resolved {
    names: Vec<Item>,
    filings: Vec<Arc<Filing>>,
    rows: Vec<Row>,
    affordances: Affordances,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    Ours,
    Theirs,
}

#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub method: Id,
    pub file: Id,
    pub line: Line,
}

#[derive(Clone, Copy, Debug)]
pub struct Owned<'held> {
    pub owner: Id,
    pub members: &'held Vec<Member>,
}

#[derive(Debug)]
pub struct Slot {
    pub above: Id,
    pub held: Id,
    pub file: Id,
    pub line: Line,
    pub written: Vec<Typed>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Typed {
    pub leaf: Leafed<Id>,
    pub within: Vec<Typed>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Spotted {
    above: Id,
    held: Id,
    file: Id,
    line: Line,
    spot: Id,
    named: Id,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub struct Leafed<Held> {
    pub marks: Vec<Mark>,
    pub held: BTreeSet<Held>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
struct Taken<Held> {
    marks: Vec<Mark>,
    leaves: Vec<Leafed<Held>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub struct Shaped<Held> {
    borne: BTreeSet<Held>,
    taken: Vec<Taken<Held>>,
}

#[derive(Debug, Default)]
struct Affordances {
    owners: BTreeMap<Id, Vec<Member>>,
    borne: BTreeMap<Id, Id>,
    slots: Vec<Slot>,
    standard: BTreeMap<Id, Standard>,
    own: BTreeSet<Item>,
}

impl Id {
    fn found<Known: Ord>(sorted: &[Known], known: &Known) -> Id {
        match sorted.binary_search(known) {
            Ok(at) => Id(Count::new(at)),
            Err(_unknown) => unreachable!(),
        }
    }

    fn of<Held>(self, known: &[Held]) -> &Held {
        self.0.held(known).unwrap_or_else(|| unreachable!())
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

    fn rows(&self, file: Id, every: &[&Item]) -> Vec<Row> {
        let ids: Vec<Id> = self.named.iter().map(|item| Id::found(every, &item)).collect();
        let stating = self.claims.iter().map(|claim| {
            let [subject, object] = [&claim.subject, &claim.object].map(|item| *Id::found(&self.named, item).of(&ids));
            Row { relation: claim.relation, file, subject, object, line: claim.line }
        });
        stating.collect()
    }
}

impl Affordances {
    fn of(resolved: &Resolved) -> Affordances {
        let declares = || resolved.stated(Relation::Declares);
        let affording = declares().filter(|row| {
            let owner = resolved.item(row.subject);
            let housed = owner.steps().first().is_some_and(|step| Kind::from(step) == Kind::Module);
            housed && owner.kind() == Kind::Type && resolved.item(row.object).kind() == Kind::Term
        });
        let members = affording.map(|row| {
            let held = Member { method: row.object, file: row.file, line: row.line };
            BTreeMap::from([(row.subject, vec![held])])
        });
        let holds = resolved.stated(Relation::Holds);
        let borne = holds.filter(|row| resolved.item(row.subject).kind() == Kind::Term);
        let spoken = Standard::every()
            .into_iter()
            .flat_map(|known| [Kind::Type, Kind::Trait].map(|kind| (known.item(kind), known)));
        let standard = spoken.filter_map(|(item, known)| Some((resolved.numbered(&item)?, known))).collect();
        Threads::both(
            || Measure::total(members.collect::<Vec<BTreeMap<Id, Vec<Member>>>>()),
            || Slot::every(resolved),
            |owners, slots| Affordances {
                owners,
                borne: borne.map(|row| (row.subject, row.object)).collect(),
                slots,
                standard,
                own: resolved.filings.iter().map(|filing| filing.krate.clone()).collect(),
            },
        )
    }
}

impl Slot {
    fn every(resolved: &Resolved) -> Vec<Slot> {
        let shaping = resolved.stated(Relation::Declares).filter(|row| resolved.item(row.object).shaping().is_some());
        let within: BTreeMap<Id, Id> = shaping.map(|row| (row.object, row.subject)).collect();
        let names = resolved.stated(Relation::Names(Anchor::Known));
        let written = names.filter_map(|row| {
            let held = within.get(&row.subject).copied()?;
            let above = within.get(&held).copied()?;
            Some(Spotted { above, held, file: row.file, line: row.line, spot: row.subject, named: row.object })
        });
        let spotted = written.collect::<Vec<Spotted>>().sorted();
        let slots = spotted.chunk_by(|one, two| one.held == two.held && one.file == two.file && one.line == two.line);
        slots.collect::<Vec<&[Spotted]>>().spread(|leaves| Slot::of(resolved, leaves)).into_iter().flatten().collect()
    }

    fn of(resolved: &Resolved, spotted: &[Spotted]) -> Option<Slot> {
        let first = spotted.first()?;
        let written = Spotted::typed(resolved, resolved.item(first.held), spotted);
        Some(Slot { above: first.above, held: first.held, file: first.file, line: first.line, written })
    }

    pub fn types(&self) -> impl Iterator<Item = &Typed> {
        self.written.iter().flat_map(Typed::types)
    }

    pub fn named(&self) -> impl Iterator<Item = Id> {
        self.types().flat_map(|typed| typed.leaf.held.iter().copied())
    }

    #[must_use]
    pub fn head(&self) -> Option<Id> {
        self.named().next()
    }
}

impl Spotted {
    fn typed(resolved: &Resolved, above: &Item, spotted: &[Spotted]) -> Vec<Typed> {
        let address = |spot: Id| resolved.item(spot).steps().get(above.steps().len()..).unwrap_or_default();
        let deep = |leaf: &Spotted| address(leaf.spot).iter().filter(|step| step.mark().is_none()).count();
        let top = spotted.first().map(deep);
        let chunks = spotted.chunk_by(|one, two| one.spot == two.spot || Some(deep(two)) > top);
        let leaves = chunks.filter_map(|chunk| {
            let spot = chunk.first()?.spot;
            let (own, inside) = chunk.split_at_checked(chunk.partition_point(|leaf| leaf.spot <= spot))?;
            let marks = address(spot).iter().filter_map(Step::mark).collect();
            let leaf = Leafed { marks, held: own.iter().map(|leaf| leaf.named).collect() };
            Some(Typed { leaf, within: Spotted::typed(resolved, above, inside) })
        });
        leaves.collect()
    }
}

impl Typed {
    pub fn types(&self) -> impl Iterator<Item = &Typed> {
        let levels = iter::successors(Some(vec![self]), |level| {
            let inside: Vec<&Typed> = level.iter().flat_map(|typed| &typed.within).collect();
            Some(inside).filter(|deeper| !deeper.is_empty())
        });
        levels.flatten()
    }

    #[must_use]
    pub fn known(&self, graph: &Resolved) -> Option<Standard> {
        self.leaf.held.iter().find_map(|held| graph.standard(*held))
    }
}

impl Resolved {
    pub(crate) fn of(files: &[Heard], resolving: &Resolving, spent: &mut Spent) -> Resolved {
        let filings: Vec<Arc<Filing>> = files.iter().map(|heard| Arc::clone(&heard.filing)).collect();
        let stated: Vec<Stated> =
            spent.timed(Stage::Resolve, || files.spread(|heard| Stated::of(resolving.stated(heard, &heard.claims))));
        let read = spent.timed(Stage::Intern, || {
            let mut held = stated.iter().flat_map(|one| &one.named).collect::<Vec<&Item>>().sorted();
            held.dedup();
            let numbered: Vec<(Count, &Stated)> = Count::of(&stated).each().zip(&stated).collect();
            let interned = numbered.spread(|(at, one)| one.rows(Id(at), &held));
            let names: Vec<Item> = held.into_iter().cloned().collect();
            let mut rows = interned.into_iter().flatten().collect::<Vec<Row>>().sorted();
            rows.dedup();
            Resolved { names, filings, rows, affordances: Affordances::default() }
        });
        let affordances = spent.timed(Stage::Afford, || Affordances::of(&read));
        Resolved { affordances, ..read }
    }

    pub fn stated(&self, relation: Relation) -> impl Iterator<Item = &Row> {
        let first = self.rows.partition_point(|row| row.relation < relation);
        let past = self.rows.partition_point(|row| row.relation <= relation);
        self.rows.get(first..past).into_iter().flatten()
    }

    #[must_use]
    pub fn queries(&self) -> Queries {
        Queries(self.names.iter().filter(|item| item.kind() == Kind::Query).map(Text::from).collect())
    }

    #[must_use]
    pub fn item(&self, id: Id) -> &Item {
        id.of(&self.names)
    }

    pub fn read(&self) -> impl Iterator<Item = &Filing> {
        self.filings.iter().map(|filing| &**filing)
    }

    #[must_use]
    pub fn filing(&self, file: Id) -> &Filing {
        let held: &Arc<Filing> = file.of(&self.filings);
        held
    }

    pub fn owners(&self) -> impl Iterator<Item = Owned<'_>> {
        self.affordances.owners.iter().map(|(owner, members)| Owned { owner: *owner, members })
    }

    #[must_use]
    pub fn slots(&self) -> &[Slot] {
        &self.affordances.slots
    }

    pub(crate) fn standard(&self, held: Id) -> Option<Standard> {
        self.affordances.standard.get(&held).copied()
    }

    #[must_use]
    pub fn numbered(&self, item: &Item) -> Option<Id> {
        self.names.binary_search(item).into_iter().next().map(|at| Id(Count::new(at)))
    }

    fn below(&self, above: Id) -> &[Slot] {
        let first = self.affordances.slots.partition_point(|slot| slot.above < above);
        let past = self.affordances.slots.partition_point(|slot| slot.above <= above);
        self.affordances.slots.get(first..past).unwrap_or_default()
    }

    pub fn bearing(&self, above: Id, worn: Option<Mark>) -> impl Iterator<Item = &Slot> {
        self.below(above).iter().filter(move |slot| self.item(slot.held).marks().last().copied() == worn)
    }

    pub fn fields(&self, owner: Id) -> impl Iterator<Item = &Slot> {
        let declared = self.numbered(&self.item(owner).trimmed(Trim::Declared));
        declared.into_iter().flat_map(|above| self.bearing(above, Some(Mark::Held)))
    }

    #[must_use]
    pub fn given(&self, method: Id) -> Option<&Slot> {
        self.bearing(method, Some(Mark::Returned)).next()
    }

    #[must_use]
    pub fn colour(&self, method: Id) -> Option<Vec<Id>> {
        self.bearing(method, Some(Mark::Coloured)).next().map(|slot| slot.named().collect())
    }

    #[must_use]
    pub fn shaped(&self, method: Id) -> Shaped<Id> {
        let shown = self.below(method).iter().filter_map(|slot| {
            let marks = self.item(slot.held).marks();
            let apart = marks.iter().any(|mark| matches!(mark, Mark::Coloured | Mark::Bounded));
            (!apart).then(|| Taken { marks, leaves: slot.types().map(|typed| typed.leaf.clone()).collect() })
        });
        Shaped { borne: self.affordances.borne.get(&method).copied().into_iter().collect(), taken: shown.collect() }
    }

    #[must_use]
    pub fn worn(&self, method: Id) -> Option<&Item> {
        let colour = self.colour(method)?;
        colour.first().map(|held| self.item(*held))
    }

    #[must_use]
    pub fn author(&self, held: Id) -> Author {
        let item = self.worn(held).unwrap_or_else(|| self.item(held));
        let shapes = matches!(self.standard(held), Some(Standard::Unit | Standard::Never));
        let projected = item.steps().iter().any(|step| Kind::from(step) == Kind::Local);
        let owned = self.affordances.own.contains(&item.crated(Grain::Whole));
        if shapes || projected || owned { Author::Ours } else { Author::Theirs }
    }

    #[must_use]
    pub fn receiver(&self, method: Id) -> Option<Mark> {
        self.affordances.borne.get(&method).and_then(|borne| self.item(*borne).mark())
    }

    #[must_use]
    pub fn spanned(&self, member: &Member) -> RangeInclusive<Line> {
        let lines = || self.bearing(member.method, None).map(|held| held.line).chain([member.line]);
        lines().min().unwrap_or(member.line)..=lines().max().unwrap_or(member.line)
    }
}

impl<Held: Ord> Shaped<Held> {
    pub fn mapped<Other: Ord>(&self, roled: &impl Fn(&Held) -> Other) -> Shaped<Other> {
        let borne = self.borne.iter().map(roled).collect();
        Shaped { borne, taken: self.taken.iter().map(|taken| taken.mapped(roled)).collect() }
    }

    pub fn held(&self) -> impl Iterator<Item = &Held> {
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
