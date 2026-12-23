use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::Measure;

use crate::claims::{Anchor, Grain, Item, Kind, Mark, Relation, Trim};
use crate::finding::Finding;
use crate::program::Program;
use crate::resolved::{Resolved, Row};
use crate::rule::Rule;
use crate::workspace::{Package, Stage};

#[derive(Debug)]
pub(crate) struct PortModel;

#[derive(Debug)]
struct ForeignFact {
    foreign: Item,
    package: Item,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Foreign<'held> {
    #[strum(
        to_string = "pub use of {0}",
        message = "wrap what callers need in the port's own types instead of re-exporting the library"
    )]
    Leaked(&'held str),
    #[strum(
        to_string = "{named} is a foreign interface named in the code of {holders}",
        message = "confine it to one port crate that wraps it in our own types, and depend on that crate"
    )]
    Shared { named: &'held str, holders: &'held str },
}

#[derive(Debug)]
struct Naming<'held> {
    foreign: &'held Item,
    package: &'held Arc<Package>,
    row: &'held Row,
}

impl PortModel {
    pub(crate) fn heard(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let resolved = &program.graph;
        let by_name: BTreeMap<Item, &Arc<Package>> =
            packages.iter().map(|package| (package.krate.clone(), package)).collect();
        let namings: Vec<Naming<'_>> = PortModel::namings(resolved, &by_name).collect();
        let signed = namings.iter().map(|naming| ForeignFact {
            foreign: naming.foreign.crated(Grain::Whole),
            package: naming.package.krate.clone(),
        });
        let spoken = program.bodies.heard().flat_map(|speech| {
            let declaring = by_name.get(&speech.filing.krate);
            let named = speech.claims.iter().filter_map(move |claim| {
                let package = declaring?;
                let foreign = package.declares(&claim.object)?;
                Some(ForeignFact { foreign, package: package.krate.clone() })
            });
            named.collect::<Vec<ForeignFact>>()
        });
        let shared = PortModel::shared(signed.chain(spoken), &by_name, packages);
        let leaking = namings.iter().filter(|naming| resolved.item(naming.row.subject).mark() == Some(Mark::Exported));
        let leaked = leaking.map(|naming| {
            let found = naming.row.line.found(&Foreign::Leaked(naming.foreign.shown()));
            found.in_file(Rule::PortModel, &resolved.filing(naming.row.file).path)
        });
        shared.into_iter().chain(leaked).collect()
    }

    fn namings<'held>(
        resolved: &'held Resolved,
        by_name: &BTreeMap<Item, &'held Arc<Package>>,
    ) -> impl Iterator<Item = Naming<'held>> {
        let named = resolved.stated(Relation::Names(Anchor::Known));
        named.filter_map(|row| {
            let within = resolved.item(row.subject).trimmed(Trim::Unmarked).kind();
            (within == Kind::Module).then_some(within)?;
            let package = by_name.get(&resolved.filing(row.file).krate).copied()?;
            let foreign = resolved.item(row.object);
            package.declares(foreign)?;
            Some(Naming { foreign, package, row })
        })
    }

    fn shared<'held>(
        named: impl Iterator<Item = ForeignFact>,
        by_name: &BTreeMap<Item, &'held Arc<Package>>,
        packages: &'held [Arc<Package>],
    ) -> Vec<Finding> {
        let staged = named.map(|fact| {
            let stage = by_name.get(&fact.package).map_or(Stage::Run, |package| package.stage(packages));
            BTreeMap::from([((fact.foreign, stage), BTreeSet::from([fact.package]))])
        });
        let namers: BTreeMap<(Item, Stage), BTreeSet<Item>> = BTreeMap::total(staged);
        let shared = namers.into_iter().filter(|(_foreign, named_by)| named_by.len() > 1);
        shared
            .flat_map(|((foreign, _stage), named_by)| {
                let listed = named_by.iter().map(Item::shown).collect::<Vec<&str>>().join(", ");
                let declaring = named_by.iter().filter_map(|name| by_name.get(name));
                declaring
                    .filter_map(|package| {
                        let held = package.dependencies.iter().find(|dependency| dependency.krate == foreign);
                        held.map(|dependency| {
                            let held_twice = Foreign::Shared { named: foreign.shown(), holders: &listed };
                            package.flagged(Rule::PortModel, dependency.line.found(&held_twice))
                        })
                    })
                    .collect::<Vec<Finding>>()
            })
            .collect()
    }
}
