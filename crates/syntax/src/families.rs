use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::RangeInclusive;

use file_ports::Location;
use json_derive::Ours;
use newtype_derive::{Newtype, Serialize};
use pipeline::Measure;

use crate::claims::{Grain, Item, Kind, Mark, Step};
use crate::finding::Line;
use crate::named::Named;
use crate::resolved::{Id, Member, Resolved, Shaped};

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Filed(Location);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot(usize);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spelling(String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Site {
    path: Filed,
    start: Line,
    end: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Role<Held> {
    Threaded(Spot),
    Borne(Mark),
    Named(Held),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Stage<Held> {
    worn: Vec<Held>,
    shaped: Shaped<Held>,
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Shape(Vec<Stage<Role<Spelling>>>);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Family {
    shape: Shape,
    sites: Vec<Site>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Families(Vec<Family>);

#[derive(Clone, Copy, Debug)]
struct Joint {
    member: Member,
    owner: Id,
    gives: Id,
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Standing {
    Missed,
    Kept(Shape),
    Gone(Shape),
}

#[derive(Clone, Debug)]
struct Chain(Vec<Joint>);

#[derive(Debug)]
struct Pipelines<'held> {
    graph: &'held Resolved,
    read: BTreeSet<Location>,
    joints: BTreeMap<Id, Vec<Joint>>,
}

impl Families {
    pub(crate) fn of(graph: &Resolved) -> Families {
        Pipelines::of(graph).families()
    }

    pub(crate) fn listed(&self) -> &[Family] {
        &self.0
    }
}

impl<'held> Pipelines<'held> {
    const DEEP: usize = 2;
    const LEAST: usize = 2;
    const JOINT: &'static str = "::";

    fn of(graph: &'held Resolved) -> Pipelines<'held> {
        let stepped = graph.owners().flat_map(|owned| {
            owned.members.iter().filter_map(move |member| {
                let gives = graph.given(member.method)?.head()?;
                let joint = Joint { member: *member, owner: owned.owner, gives };
                Some(BTreeMap::from([(owned.owner, vec![joint])]))
            })
        });
        let read = graph.read().map(|path| Location::clone(path)).collect();
        Pipelines { graph, read, joints: Measure::total(stepped) }
    }

    fn families(&self) -> Families {
        let keyed = self.chains().into_iter().map(|chain| BTreeMap::from([(self.keyed(&chain), vec![chain])]));
        let grouped: BTreeMap<Vec<Stage<Role<Id>>>, Vec<Chain>> = Measure::total(keyed);
        let families = grouped.iter().filter_map(|(shape, chains)| self.family(shape, chains));
        let listed: BTreeSet<Family> = families.collect();
        Families(listed.into_iter().collect())
    }

    fn chains(&self) -> Vec<Chain> {
        let shortest: Vec<Chain> = self.joints.values().flatten().map(|joint| Chain(vec![*joint])).collect();
        let grown = iter::successors(Some(shortest), |held| {
            let longer: Vec<Chain> = held.iter().flat_map(|chain| self.onward(chain)).collect();
            Some(longer).filter(|found| !found.is_empty())
        });
        grown.take(Pipelines::DEEP).flatten().collect()
    }

    fn onward(&self, chain: &Chain) -> Vec<Chain> {
        let threaded = chain.threaded();
        let reached =
            chain.0.last().map_or(&[][..], |last| self.joints.get(&last.gives).map_or(&[][..], Vec::as_slice));
        let fresh = reached.iter().filter(|joint| !threaded.contains_key(&joint.owner));
        fresh.map(|joint| Chain(chain.0.iter().copied().chain([*joint]).collect())).collect()
    }

    fn family(&self, shape: &[Stage<Role<Id>>], chains: &[Chain]) -> Option<Family> {
        let told = self.informative(shape).map(|_named| chains)?;
        let owners: BTreeSet<Id> = told.iter().filter_map(|chain| chain.0.first().map(|joint| joint.owner)).collect();
        let several = (owners.len() >= Pipelines::LEAST).then_some(chains)?;
        let sites: BTreeSet<Site> =
            several.iter().flat_map(|chain| chain.0.iter()).map(|joint| self.site(&joint.member)).collect();
        let shown = shape.iter().map(|stage| stage.mapped(&|role| self.shown(role)));
        Some(Family { shape: Shape::new(shown.collect()), sites: sites.into_iter().collect() })
    }

    fn informative(&self, shape: &[Stage<Role<Id>>]) -> Option<&Item> {
        shape.iter().flat_map(Stage::roles).find_map(|role| self.inside(role))
    }

    fn inside(&self, role: &Role<Id>) -> Option<&Item> {
        let named = match role {
            Role::Named(held) => Some(self.graph.item(*held)),
            Role::Threaded(_spot) => None,
            Role::Borne(_mark) => None,
        }?;
        let placed = named.steps().first().filter(|first| first.marked(Mark::Prelude).is_none());
        placed.map(|_first| named)
    }

    fn site(&self, member: &Member) -> Site {
        let path = Filed::new(Location::clone(&self.graph.filing(member.file).path));
        let (start, end) = self.graph.spanned(member).into_inner();
        Site { path, start, end }
    }

    fn keyed(&self, chain: &Chain) -> Vec<Stage<Role<Id>>> {
        let threaded = chain.threaded();
        chain.0.iter().map(|joint| self.stage(&threaded, joint.member.method)).collect()
    }

    fn stage(&self, threaded: &BTreeMap<Id, Spot>, method: Id) -> Stage<Role<Id>> {
        let roled = |held: &Id| self.roled(threaded, *held);
        let worn = self.graph.colour(method).unwrap_or_default();
        Stage { worn: worn.iter().map(roled).collect(), shaped: self.graph.shaped(method).mapped(&roled) }
    }

    fn roled(&self, threaded: &BTreeMap<Id, Spot>, held: Id) -> Role<Id> {
        let item = self.graph.item(held);
        match (item.sole(), threaded.get(&held)) {
            (Some(mark), _spot) => Role::Borne(mark),
            (None, Some(spot)) => Role::Threaded(*spot),
            (None, None) => Role::Named(held),
        }
    }

    fn shown(&self, role: &Role<Id>) -> Role<Spelling> {
        match role {
            Role::Threaded(spot) => Role::Threaded(*spot),
            Role::Borne(mark) => Role::Borne(*mark),
            Role::Named(held) => Role::Named(self.spelling(*held)),
        }
    }

    fn spelling(&self, held: Id) -> Spelling {
        let item = self.graph.item(held);
        let krate = item.crated(Grain::Whole);
        let names = item.spelled(self.rooted(item).map_or(Grain::Whole, |_root| Grain::Rooted));
        let spelled = [krate.shown()].into_iter().chain(names.iter().map(Named::read));
        Spelling::new(spelled.collect::<Vec<&str>>().join(Pipelines::JOINT))
    }

    fn rooted<'item>(&self, item: &'item Item) -> Option<&'item Step> {
        let first = item.steps().first().and_then(|step| step.kinded(Kind::Module))?;
        Some(first).filter(|root| self.read.contains(&Location::from(root.shown())))
    }
}

impl Chain {
    fn threaded(&self) -> BTreeMap<Id, Spot> {
        let spotted = self.0.iter().enumerate().map(|(at, joint)| (joint.owner, Spot::new(at)));
        spotted.rev().collect()
    }
}

impl<Held: Ord> Stage<Held> {
    fn roles(&self) -> impl Iterator<Item = &Held> {
        self.worn.iter().chain(self.shaped.held())
    }

    fn mapped<Other: Ord>(&self, roled: &impl Fn(&Held) -> Other) -> Stage<Other> {
        Stage { worn: self.worn.iter().map(roled).collect(), shaped: self.shaped.mapped(roled) }
    }
}

impl Family {
    pub(crate) fn sites(&self) -> &[Site] {
        &self.sites
    }

    pub(crate) fn standing(&self, covered: usize, after: &[Family], files: &BTreeSet<&str>) -> Standing {
        let within = |family: &Family| {
            let sited = family.sites.iter().filter(|site| files.iter().any(|file| site.holding(file).is_some()));
            sited.count()
        };
        let kept = || after.iter().any(|later| later.shape == self.shape && within(later) >= Pipelines::LEAST);
        match covered >= Pipelines::LEAST {
            true if kept() => Standing::Kept(self.shape.clone()),
            true => Standing::Gone(self.shape.clone()),
            false => Standing::Missed,
        }
    }
}

impl Site {
    pub(crate) fn holding(&self, file: &str) -> Option<RangeInclusive<Line>> {
        let named = self.path.0 == Location::from(file);
        named.then_some(self.start..=self.end)
    }
}
