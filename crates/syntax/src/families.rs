use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::RangeInclusive;

use file_ports::Location;
use newtype::{Newtype, Ours, Serialize, Wrapping};
use pipeline::Measure;

use crate::afforded::{Afforded, Shaped};
use crate::claims::{Grain, Item, Kind, Mark, Step};
use crate::resolved::{Id, Resolved};

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Filed(Location);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Line(usize);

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

pipeline::measured! {
    #[derive(Debug)]
    pub struct Families(Vec<Family>);
}

#[derive(Clone, Copy, Debug)]
struct Joint {
    method: Id,
    owner: Id,
    gives: Id,
}

#[derive(Clone, Debug)]
struct Chain(Vec<Joint>);

#[derive(Debug)]
struct Pipelines<'held> {
    afforded: &'held Afforded<'held>,
    read: BTreeSet<Location>,
    joints: BTreeMap<Id, Vec<Joint>>,
}

impl Families {
    pub(crate) fn of(resolved: &Resolved) -> Families {
        let afforded = Afforded::of(resolved);
        Pipelines::of(&afforded).families()
    }

    pub(crate) fn listed(&self) -> &[Family] {
        &self.0
    }
}

impl<'held> Pipelines<'held> {
    const DEEP: usize = 2;
    const LEAST: usize = 2;
    const JOINT: &'static str = "::";

    fn of(afforded: &'held Afforded<'held>) -> Pipelines<'held> {
        let stepped = afforded.owners().flat_map(|owned| {
            owned.members.iter().filter_map(move |member| {
                let gives = afforded.giving(member.method)?;
                let joint = Joint { method: member.method, owner: owned.owner, gives };
                Some(BTreeMap::from([(owned.owner, vec![joint])]))
            })
        });
        let read = afforded.resolved().read().map(|path| Location::clone(path)).collect();
        Pipelines { afforded, read, joints: Measure::total(stepped) }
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
            several.iter().flat_map(|chain| chain.0.iter()).filter_map(|joint| self.site(joint.method)).collect();
        let shown = shape.iter().map(|stage| stage.mapped(&|role| self.shown(role)));
        Some(Family { shape: Shape::new(shown.collect()), sites: sites.into_iter().collect() })
    }

    fn informative(&self, shape: &[Stage<Role<Id>>]) -> Option<&Item> {
        shape.iter().flat_map(Stage::roles).find_map(|role| self.inside(role))
    }

    fn inside(&self, role: &Role<Id>) -> Option<&Item> {
        let named = match role {
            Role::Named(held) => Some(self.afforded.resolved().item(*held)),
            Role::Threaded(_spot) => None,
            Role::Borne(_mark) => None,
        }?;
        Some(named).filter(|item| !item.steps().is_empty())
    }

    fn site(&self, method: Id) -> Option<Site> {
        let spanned = self.afforded.spanned(method)?;
        let path = Filed::new(Location::clone(&spanned.path));
        Some(Site { path, start: Line::new(spanned.start), end: Line::new(spanned.end) })
    }

    fn keyed(&self, chain: &Chain) -> Vec<Stage<Role<Id>>> {
        let threaded = chain.threaded();
        chain.0.iter().map(|joint| self.stage(&threaded, joint.method)).collect()
    }

    fn stage(&self, threaded: &BTreeMap<Id, Spot>, method: Id) -> Stage<Role<Id>> {
        let roled = |held: &Id| self.roled(threaded, *held);
        let worn = self.afforded.colour(method).unwrap_or_default();
        Stage { worn: worn.iter().map(roled).collect(), shaped: self.afforded.shaped(method).mapped(&roled) }
    }

    fn roled(&self, threaded: &BTreeMap<Id, Spot>, held: Id) -> Role<Id> {
        let item = self.afforded.resolved().item(held);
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
        let item = self.afforded.resolved().item(held);
        let krate = item.crated(Grain::Whole);
        let names = item.spelled(self.rooted(item).map_or(Grain::Whole, |_root| Grain::Rooted));
        let spelled = [krate.shown().to_owned()].into_iter().chain(names);
        Spelling::new(spelled.collect::<Vec<String>>().join(Pipelines::JOINT))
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
    pub(crate) const LEAST: usize = Pipelines::LEAST;

    pub(crate) fn sites(&self) -> &[Site] {
        &self.sites
    }

    pub(crate) fn within(&self, files: &BTreeSet<&str>) -> usize {
        self.sites.iter().filter(|site| files.iter().any(|file| site.holding(file).is_some())).count()
    }

    pub(crate) fn key(&self) -> &Shape {
        &self.shape
    }
}

impl Site {
    pub(crate) fn holding(&self, file: &str) -> Option<RangeInclusive<usize>> {
        let named = *self.path.inner() == Location::from(file);
        named.then(|| *self.start.inner()..=*self.end.inner())
    }
}
