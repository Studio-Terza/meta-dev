use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claims::{Along, Grain, Kin, Kind, Known, Named, Place, Standard};
use file_ports::{Joint, Text};
use graph::Program;
use workspace::{Claim, Claimed, Package};

use crate::finding::Finding;
use crate::rule::Rule;
use crate::used::{Overlap, Use};

#[derive(Debug)]
pub(crate) struct PortClaims;

#[derive(Clone, Copy, Debug)]
struct Claiming<'held> {
    package: &'held Package,
    claim: &'held Claim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Stake<'held> {
    holder: &'held Text,
    kind: Claimed,
    name: &'held Text,
}

impl<'held> From<Claiming<'held>> for Stake<'held> {
    fn from(held: Claiming<'held>) -> Stake<'held> {
        Stake { holder: &held.package.name, kind: held.claim.claimed, name: &held.claim.name }
    }
}

#[derive(Clone, Copy, Debug)]
struct Meeting<'held> {
    held: Claiming<'held>,
    used: Use<'held>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Owned<'held> {
    #[strum(
        to_string = "claims {kind} {name} but never names it",
        message = "name what the port claims in its shipped code, or drop the claim"
    )]
    Unnamed { kind: Claimed, name: &'held Text },
    #[strum(
        to_string = "{kind} {name} is claimed by {holders}",
        message = "keep each foreign interface in one port crate, and have the others use that port"
    )]
    Shared { kind: Claimed, name: &'held Text, holders: Text },
    #[strum(
        to_string = "names {name}, which {holder} claims",
        message = "keep each foreign interface in one port crate, and have the others use that port"
    )]
    Elsewhere { name: &'held Text, holder: &'held Text },
    #[strum(
        to_string = "names {name}, which starts processes, and no port claims it",
        message = "move it behind a port whose [package.metadata.port.owns] claims it"
    )]
    Unclaimed { name: Text },
}

impl PortClaims {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let every = packages.iter().flat_map(|package| package.claims.iter().map(|claim| Claiming { package, claim }));
        let claiming: Vec<Claiming<'_>> = every.collect();
        let meetings = Use::every(program).flat_map(|used| {
            let holding = claiming.iter().filter(move |held| used.meeting(held.claim) == Overlap::Shared);
            holding.map(move |held| Meeting { held: *held, used })
        });
        let (own, foreign): (Vec<Meeting<'_>>, Vec<Meeting<'_>>) =
            meetings.partition(|met| met.held.package.krate.kin(&met.used.filing.krate) == Kin::Own);
        let shipped = own.iter().filter(|met| met.used.filing.place == Place::Shipped);
        let named: BTreeSet<Stake<'_>> = shipped.map(|met| Stake::from(met.held)).collect();
        let judged = claiming.iter().flat_map(|held| {
            let Claiming { package, claim } = held;
            let (kind, name) = (claim.claimed, &claim.name);
            let sharing = claiming.iter().filter(|other| Overlap::of(other.claim, claim) == Overlap::Shared);
            let holders: BTreeSet<&Text> = sharing.map(|other| &other.package.name).collect();
            let several = holders.first() != holders.last();
            let shared = several.then(|| Owned::Shared { kind, name, holders: Joint::Listed.joining(&holders) });
            let unnamed = (!named.contains(&Stake::from(*held))).then_some(Owned::Unnamed { kind, name });
            let found = [shared, unnamed].into_iter().flatten();
            found.map(|owned| Rule::PortClaims.found(&package.manifest, claim.line, &owned)).collect::<Vec<Finding>>()
        });
        let spoken = foreign.iter().filter(|met| met.held.claim.claimed != Claimed::Crates);
        let away = spoken.map(|Meeting { held: Claiming { package, claim }, used }| {
            let elsewhere = Owned::Elsewhere { name: &claim.name, holder: &package.name };
            let path = &used.filing.path;
            let key = (Arc::clone(path), used.line, &claim.name);
            (key, Rule::PortClaims.found(path, used.line, &elsewhere))
        });
        let command = Standard::Process.item(Kind::Type).spelled(Grain::Whole);
        let process: Vec<Named> = [Named::told(&Known::Std)].into_iter().chain(command).collect();
        let unclaimed = Use::every(program).filter(|used| {
            let starting = used.reached.along(&process) == Along::Within;
            starting && claiming.iter().all(|held| used.meeting(held.claim) == Overlap::Apart)
        });
        let unheld = unclaimed.map(|used| {
            let path = &used.filing.path;
            let name = Joint::Path.joining(&process);
            ((Arc::clone(path), used.line), Rule::PortClaims.found(path, used.line, &Owned::Unclaimed { name }))
        });
        let once: BTreeMap<_, Finding> = away.collect();
        let apart: BTreeMap<_, Finding> = unheld.collect();
        judged.chain(once.into_values()).chain(apart.into_values()).collect()
    }
}
