use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::Measure;

use crate::claims::{Anchor, Grain, Item, Kind, Mark, Relation, Trim};
use crate::finding::Finding;
use crate::program::Program;
use crate::resolved::{Resolved, Row};
use crate::workspace::{Package, Stage};

#[derive(Debug)]
pub(crate) struct PortModel;

#[derive(Debug)]
struct ForeignFact {
    foreign: Item,
    package: Item,
}

#[derive(Debug)]
struct Naming<'held> {
    foreign: &'held Item,
    package: &'held Arc<Package>,
    row: &'held Row,
}

impl PortModel {
    pub(crate) const HEADLINE: &'static str =
        "a foreign crate named in code lives in exactly one port crate per stage, expansion or run";

    const FIX: &'static str = "confine it to one port crate that wraps it in our own types, and depend on that crate";
    const LEAK_FIX: &'static str = "wrap what callers need in the port's own types instead of re-exporting the library";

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
        let leaked = namings.iter().filter_map(|naming| PortModel::exported(resolved, naming.row).map(|_| naming)).map(
            |naming| {
                let said = format_args!("pub use of {}", naming.foreign.shown());
                let found = naming.row.line.found(said, PortModel::LEAK_FIX);
                found.in_file(PortModel::HEADLINE, &resolved.filing(naming.row.file).path)
            },
        );
        shared.into_iter().chain(leaked).collect()
    }

    fn exported(resolved: &Resolved, row: &Row) -> Option<Mark> {
        resolved.item(row.subject).holds(Mark::Exported)
    }

    fn namings<'held>(
        resolved: &'held Resolved,
        by_name: &BTreeMap<Item, &'held Arc<Package>>,
    ) -> impl Iterator<Item = Naming<'held>> {
        let named = resolved.stated(Relation::Names(Anchor::Known));
        named.filter_map(|row| {
            resolved.item(row.subject).trimmed(Trim::Unmarked).kinded(Kind::Module).map(|_module| ())?;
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
                            let spelled = foreign.shown();
                            let said = format_args!("{spelled} is a foreign interface named in the code of {listed}");
                            package.flagged(PortModel::HEADLINE, dependency.line.found(said, PortModel::FIX))
                        })
                    })
                    .collect::<Vec<Finding>>()
            })
            .collect()
    }
}
