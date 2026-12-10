use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use newtype::Wrapping;
use pipeline::Measure;

use crate::afforded::Afforded;
use crate::claims::{Anchor, Grain, Item, Kind, Mark, Relation};
use crate::finding::{Finding, Found};
use crate::resolved::{Resolved, Row};
use crate::workspace::{Package, Stage};

#[derive(Debug)]
pub(crate) struct PortModel;

#[derive(Debug)]
struct ForeignFact {
    foreign: String,
    package: String,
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

    pub(crate) fn judged(afforded: &Afforded<'_>, packages: &[Arc<Package>]) -> Vec<Finding> {
        let resolved = afforded.resolved();
        let by_name: BTreeMap<String, &Arc<Package>> =
            packages.iter().map(|package| (package.crate_name(), package)).collect();
        let namings: Vec<Naming<'_>> = PortModel::namings(resolved, &by_name).collect();
        let shared = PortModel::shared(&namings, &by_name, packages);
        let leaked = namings.iter().filter_map(|naming| PortModel::exported(resolved, naming.row).map(|_| naming)).map(
            |naming| {
                let said = format_args!("pub use of {}", naming.foreign.shown());
                let found = Found::at(*naming.row.line.inner(), said, PortModel::LEAK_FIX);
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
        by_name: &BTreeMap<String, &'held Arc<Package>>,
    ) -> impl Iterator<Item = Naming<'held>> {
        let named = resolved.stated(Relation::Names(Anchor::Known));
        named.filter_map(|row| {
            resolved.item(row.subject).plain().kinded(Kind::Module).map(|_module| ())?;
            let package = by_name.get(&resolved.filing(row.file).krate).copied()?;
            let foreign = resolved.item(row.object).crated(Grain::Whole);
            let declared = package.dependencies().iter().any(|dependency| dependency.name() == foreign.shown());
            let outside = declared.then(|| resolved.item(row.object))?;
            Some(Naming { foreign: outside, package, row })
        })
    }

    fn shared<'held>(
        namings: &[Naming<'held>],
        by_name: &BTreeMap<String, &'held Arc<Package>>,
        packages: &'held [Arc<Package>],
    ) -> Vec<Finding> {
        let named = namings.iter().map(|naming| ForeignFact {
            foreign: naming.foreign.crated(Grain::Whole).shown().to_owned(),
            package: naming.package.crate_name(),
        });
        let staged = named.map(|fact| {
            let stage = by_name.get(&fact.package).map_or(Stage::Run, |package| package.stage(packages));
            BTreeMap::from([((fact.foreign, stage), BTreeSet::from([fact.package]))])
        });
        let namers: BTreeMap<(String, Stage), BTreeSet<String>> = BTreeMap::total(staged);
        let shared = namers.into_iter().filter(|(_foreign, named_by)| named_by.len() > 1);
        shared
            .flat_map(|((foreign, _stage), named_by)| {
                let listed = named_by.iter().map(String::as_str).collect::<Vec<&str>>().join(", ");
                let declaring = named_by.iter().filter_map(|name| by_name.get(name));
                declaring
                    .filter_map(|package| {
                        let held = package.dependencies().iter().find(|dependency| dependency.name() == foreign);
                        held.map(|dependency| {
                            let problem = format!("{foreign} is a foreign interface named in the code of {listed}");
                            Found::at(dependency.line(), problem, PortModel::FIX)
                                .in_file(PortModel::HEADLINE, package.manifest())
                        })
                    })
                    .collect::<Vec<Finding>>()
            })
            .collect()
    }
}
