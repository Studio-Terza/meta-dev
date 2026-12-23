use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use claims::{Grain, Item, Kind, Line, Mark, Named, Step};
use file_ports::{Joint, Location, Text};
use graph::{Id, Member, Resolved, Shaped};
use json_derive::Ours;
use newtype_derive::{Deserialize, Newtype, Serialize};
use number_ports::Count;
use pipeline::Measure;

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot(Count);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spelling(Text);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize, Ours)]
pub(crate) struct Site {
    path: Location,
    start: Line,
    end: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Role<Held> {
    Threaded(Spot),
    Borne(Mark),
    Named(Held),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize, Ours)]
pub(crate) struct Stage<Held: Ord> {
    worn: Vec<Held>,
    shaped: Shaped<Held>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Shape(Vec<Stage<Role<Spelling>>>);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize, Ours)]
pub struct Family {
    shape: Shape,
    sites: Vec<Site>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Families(Vec<Family>);

#[derive(Clone, Copy, Debug)]
struct Link {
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
struct Chain(Vec<Link>);

#[derive(Debug)]
struct Pipelines<'held> {
    graph: &'held Resolved,
    read: BTreeSet<Location>,
    joints: BTreeMap<Id, Vec<Link>>,
}

impl Families {
    #[must_use]
    pub fn of(graph: &Resolved) -> Families {
        Pipelines::of(graph).families()
    }

    #[must_use]
    pub fn listed(&self) -> &[Family] {
        &self.0
    }
}

impl<'held> Pipelines<'held> {
    fn of(graph: &'held Resolved) -> Pipelines<'held> {
        let stepped = graph.owners().flat_map(|owned| {
            owned.members.iter().filter_map(move |member| {
                let gives = graph.given(member.method)?.head()?;
                let joint = Link { member: *member, owner: owned.owner, gives };
                Some(BTreeMap::from([(owned.owner, vec![joint])]))
            })
        });
        let read = graph.read().map(|filing| Location::clone(&filing.path)).collect();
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
        let single: Vec<Chain> = self.joints.values().flatten().map(|joint| Chain(vec![*joint])).collect();
        let paired: Vec<Chain> = single.iter().flat_map(|chain| self.onward(chain)).collect();
        single.into_iter().chain(paired).collect()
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
        let several = (owners.first() != owners.last()).then_some(chains)?;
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
        let first = named.steps().first()?;
        (first.mark() != Some(Mark::Prelude)).then_some(named)
    }

    fn site(&self, member: &Member) -> Site {
        let path = Location::clone(&self.graph.filing(member.file).path);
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
        match (item.mark(), threaded.get(&held)) {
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
        let krate = Named::from(&item.crated(Grain::Whole));
        let names = item.spelled(self.rooted(item).map_or(Grain::Whole, |_root| Grain::Rooted));
        Spelling::new(Joint::Path.joining([krate].into_iter().chain(names)))
    }

    fn rooted<'item>(&self, item: &'item Item) -> Option<&'item Step> {
        let first = item.steps().first().filter(|step| Kind::from(*step) == Kind::Module);
        first.filter(|root| self.read.contains(&Location::from(&Named::from(*root))))
    }
}

impl Chain {
    fn threaded(&self) -> BTreeMap<Id, Spot> {
        let spotted = Count::of(&self.0).each().zip(&self.0).map(|(at, joint)| (joint.owner, Spot::new(at)));
        spotted.collect::<Vec<(Id, Spot)>>().into_iter().rev().collect()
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

    pub(crate) fn standing(&self, covered: Count, after: &[Family], files: &BTreeSet<&Location>) -> Standing {
        let within = |family: &Family| {
            Count::of(family.sites.iter().filter(|site| files.iter().any(|file| site.holding(file).is_some())))
        };
        let lone = Count::of([self]);
        let kept = || after.iter().any(|later| later.shape == self.shape && within(later) > lone);
        match covered.cmp(&lone) {
            Ordering::Greater if kept() => Standing::Kept(self.shape.clone()),
            Ordering::Greater => Standing::Gone(self.shape.clone()),
            Ordering::Equal | Ordering::Less => Standing::Missed,
        }
    }
}

impl Site {
    pub(crate) fn holding(&self, file: &Location) -> Option<RangeInclusive<Line>> {
        (self.path == *file).then_some(self.start..=self.end)
    }
}
