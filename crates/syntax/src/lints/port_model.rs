use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{Gathered, Measure};

use crate::claims::{Claim, Claims, Item, Kind, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Graph, Lint, Reads};
use crate::model::{Macro, Name, Path, Reach, Restricted, Use};
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::{Package, Stage};

#[derive(Debug)]
pub(crate) struct ForeignFact {
    foreign: String,
    package: String,
}

#[derive(Debug)]
pub(crate) struct PortModel<'file> {
    source: &'file Source,
    foreign: BTreeSet<String>,
    named: BTreeSet<String>,
    leaked: Gathered<Found>,
}

impl PortModel<'_> {
    const FIX: &'static str = "confine it to one port crate that wraps it in our own types, and depend on that crate";
    const LEAK_FIX: &'static str = "wrap what callers need in the port's own types instead of re-exporting the library";

    fn foreign(&self, first: Name<'_>) -> Option<String> {
        Some(first.text()).filter(|name| self.foreign.contains(name))
    }
}

impl Hooks for PortModel<'_> {
    fn import(&mut self, item: Use<'_>) -> Descent {
        let firsts: Vec<String> = item
            .leaves()
            .iter()
            .filter_map(|leaf| leaf.path().first().copied().or_else(|| leaf.end().original))
            .filter_map(|first| self.foreign(first))
            .collect();
        let public = firsts.first().filter(|_| item.visibility().reach() == Reach::Exported);
        let leaked = public
            .map(|_| Found::at(item.line(), format_args!("pub use of {}", firsts.join(", ")), PortModel::LEAK_FIX));
        self.leaked.gathering(Vec::from_iter(leaked));
        self.named.joining(BTreeSet::from_iter(firsts));
        Descent::Over
    }

    fn path(&mut self, path: Path<'_>) -> Descent {
        let qualified = path.names().nth(1).and(path.names().next());
        let named = qualified.and_then(|first| self.foreign(first));
        self.named.joining(BTreeSet::from_iter(named));
        Descent::Into
    }

    fn restricted(&mut self, _: Restricted<'_>) -> Descent {
        Descent::Over
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Path
    }
}

impl<'file> Lint<'file> for PortModel<'file> {
    const HEADLINE: &'static str =
        "a foreign crate named in code lives in exactly one port crate per stage, expansion or run";

    type Fact = Findings;

    fn new(source: &'file Source) -> PortModel<'file> {
        let foreign = source.package().dependencies().iter().map(|dependency| dependency.name().to_owned()).collect();
        PortModel { source, foreign, named: BTreeSet::new(), leaked: Gathered::default() }
    }

    fn fact(self, _source: &'file Source) -> Findings {
        Findings::found(PortModel::HEADLINE, self.source.shown(), self.leaked)
    }
}

impl<'file> Graph<'file> for PortModel<'file> {
    const READS: Reads = Reads::Declarations;

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let whole = Item::of(Kind::Crate, &krate, &[]);
        let held = self.named.iter().map(|foreign| {
            let named = Item::of(Kind::Crate, foreign, &[]);
            Claim::new(whole.clone(), Relation::Mentions, named, 0)
        });
        Claims::of(held)
    }

    fn judged(resolved: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        PortModel::judging(resolved, packages)
    }
}

impl PortModel<'_> {
    fn judging(resolved: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        let by_name: BTreeMap<String, &Arc<Package>> =
            packages.iter().map(|package| (package.crate_name(), package)).collect();
        let mentions = resolved.stated(Relation::Mentions);
        let named = mentions.filter(|row| resolved.item(row.subject).kinded(Kind::Crate).is_some()).filter_map(|row| {
            let foreign = resolved.item(row.object).kinded(Kind::Crate)?;
            let package = resolved.filing(row.file).krate.clone();
            Some(ForeignFact { foreign: foreign.shown().to_owned(), package })
        });
        let staged = named.map(|fact| {
            let stage = by_name.get(&fact.package).map_or(Stage::Run, |package| package.stage(packages));
            BTreeMap::from([((fact.foreign, stage), BTreeSet::from([fact.package]))])
        });
        let namers: BTreeMap<(String, Stage), BTreeSet<String>> = BTreeMap::total(staged);
        let shared =
            namers.into_iter().filter(|(_, named_by)| named_by.len() > 1).flat_map(|((foreign, _), named_by)| {
                let listed = named_by.iter().map(String::as_str).collect::<Vec<&str>>().join(", ");
                let declaring = named_by.iter().filter_map(|name| by_name.get(name));
                declaring
                    .filter_map(|package| {
                        let declared = package.dependencies().iter().find(|dependency| dependency.name() == foreign);
                        declared.map(|dependency| {
                            let problem = format!("{foreign} is a foreign interface named in the code of {listed}");
                            Found::at(dependency.line(), problem, PortModel::FIX)
                                .in_file(PortModel::HEADLINE, package.manifest())
                        })
                    })
                    .collect::<Vec<Finding>>()
            });
        shared.collect()
    }
}
