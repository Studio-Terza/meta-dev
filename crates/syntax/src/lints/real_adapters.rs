use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::model::{Impl, Macro, Name, Struct, Trait, Use};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum AdapterFact {
    Real { crate_name: String, name: String },
    Named { crate_name: String, name: String, path: Arc<Location>, line: usize, contract: Option<String> },
    Port { crate_name: String, name: String },
    Doubled { crate_name: String, name: String, path: Arc<Location>, line: usize, contract: Option<String> },
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct AdapterFacts(Vec<AdapterFact>);
}

#[derive(Debug)]
pub(crate) struct RealAdapters<'file> {
    source: &'file Source,
    admitted: Admitted,
    imported: BTreeMap<String, Imported>,
    facts: Vec<AdapterFact>,
}

#[derive(Clone, Debug)]
struct Imported {
    crate_name: String,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Admitted {
    Everything,
    Own { own: String, built_over: BTreeSet<String> },
    Nothing,
}

impl Admitted {
    fn contract(&self, crate_name: &str) -> Option<String> {
        match self {
            Admitted::Own { own, built_over } => built_over.contains(crate_name).then(|| own.clone()),
            Admitted::Everything | Admitted::Nothing => None,
        }
    }
}

impl RealAdapters<'_> {
    const MARK: &'static str = "Real";
    const DERIVE: &'static str = "derive";
    const PORT: &'static str = "port";
    const FILLER: &'static str = "Filler";
    const FIX: &'static str = "build over a double here, and wire the real adapter in a program's root: a binary's main.rs or a proc macro's lib.rs";
    const DOUBLED: &'static str = "record the input and feed it through the production pipeline";

    fn doubled(&self, item: Impl<'_>) -> Option<AdapterFact> {
        Some(self.source.place()).filter(|place| *place == Place::Tests)?;
        let trait_path = item.implemented()?;
        let last = trait_path.names().next_back()?;
        let written = match trait_path.names().next() {
            Some(first) if trait_path.names().len() > 1 => {
                Some(Imported { crate_name: first.text(), name: last.text() })
            }
            Some(_) | None => self.imported.get(&last.text()).cloned(),
        }?;
        (written.crate_name != self.source.package().crate_name()).then(|| AdapterFact::Doubled {
            contract: self.admitted.contract(&written.crate_name),
            crate_name: written.crate_name,
            name: written.name,
            path: Arc::clone(self.source.shown()),
            line: last.line(),
        })
    }

    fn marked(item: Impl<'_>) -> Option<Name<'_>> {
        item.implemented()?.names().next_back().filter(|mark| *mark == RealAdapters::MARK)?;
        item.ty().path()?.names().next_back()
    }

    fn named(&self, first: Option<Name<'_>>, name: Name<'_>) -> Option<AdapterFact> {
        let crate_name = first?.text();
        let admitted = match &self.admitted {
            Admitted::Everything => true,
            Admitted::Own { own, .. } => *own == crate_name,
            Admitted::Nothing => false,
        };
        (!admitted).then(|| AdapterFact::Named {
            contract: self.admitted.contract(&crate_name),
            crate_name,
            name: name.text(),
            path: Arc::clone(self.source.shown()),
            line: name.line(),
        })
    }
}

#[derive::hooked]
impl Hooks for RealAdapters<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let real = self.source.ported().and_then(|_ported| RealAdapters::marked(item));
        let fact = real
            .map(|adapter| AdapterFact::Real { crate_name: self.source.package().crate_name(), name: adapter.text() });
        let doubled = self.doubled(item);
        self.facts.extend(fact.into_iter().chain(doubled));
        Descent::Into
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let derived = item.attributes().derives(RealAdapters::DERIVE);
        let real = self.source.ported().and(derived.iter().find(|derive| **derive == RealAdapters::MARK));
        let fact = real.map(|_derived| AdapterFact::Real {
            crate_name: self.source.package().crate_name(),
            name: item.name().text(),
        });
        self.facts.extend(fact);
        Descent::Into
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let declared = item.name().text();
        let ported = item
            .attributes()
            .iter()
            .any(|attribute| attribute.path().names().next_back().is_some_and(|last| last == RealAdapters::PORT));
        let filled = ported.then(|| format!("{declared}{}", RealAdapters::FILLER));
        let ports =
            self.source.ported().map(|_ported| [Some(declared), filled].into_iter().flatten()).into_iter().flatten();
        self.facts.extend(ports.map(|name| AdapterFact::Port { crate_name: crate_name.clone(), name }));
        Descent::Into
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let leaves = item.leaves();
        let named: Vec<AdapterFact> = leaves
            .iter()
            .filter_map(|leaf| leaf.end().original.and_then(|name| self.named(leaf.path().first().copied(), name)))
            .collect();
        self.facts.extend(named);
        let imported = leaves.iter().filter_map(|leaf| {
            let crate_name = leaf.path().first()?.text();
            let name = leaf.end().original?.text();
            Some((leaf.end().bound?.text(), Imported { crate_name, name }))
        });
        self.imported.extend(imported);
        Descent::Over
    }

    fn path(&mut self, path: crate::model::Path<'_>) -> Descent {
        let named = path.names().nth(1).and_then(|second| self.named(path.names().next(), second));
        self.facts.extend(named);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for RealAdapters<'file> {
    const HEADLINE: &'static str = "a port's real adapter is named, and its traits implemented in tests, only in a program's root, its own port crate's tests, and the contract tests of a real adapter built over it";
    const READS: Reads = Reads::Every;

    type Fact = AdapterFacts;

    fn new(source: &'file Source) -> RealAdapters<'file> {
        let admitted = match (source.program_root(), source.place()) {
            (Some(_main), _) => Admitted::Everything,
            (None, Place::Tests) => Admitted::Own {
                own: source.package().crate_name(),
                built_over: source.package().built_over().collect(),
            },
            (None, Place::Shipped | Place::Elsewhere) => Admitted::Nothing,
        };
        RealAdapters { source, admitted, imported: BTreeMap::new(), facts: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> AdapterFacts {
        AdapterFacts(self.facts)
    }
}

impl Fact for AdapterFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let facts = self.0;
        let real: BTreeSet<(&str, &str)> = facts
            .iter()
            .filter_map(|fact| match fact {
                AdapterFact::Real { crate_name, name } => Some((crate_name.as_str(), name.as_str())),
                AdapterFact::Named { .. } | AdapterFact::Port { .. } | AdapterFact::Doubled { .. } => None,
            })
            .collect();
        let ports: BTreeSet<(&str, &str)> = facts
            .iter()
            .filter_map(|fact| match fact {
                AdapterFact::Port { crate_name, name } => Some((crate_name.as_str(), name.as_str())),
                AdapterFact::Named { .. } | AdapterFact::Real { .. } | AdapterFact::Doubled { .. } => None,
            })
            .collect();
        let holders: BTreeSet<&str> = real.iter().map(|(crate_name, _name)| *crate_name).collect();
        let unheld = |contract: &Option<String>| contract.as_deref().is_none_or(|own| !holders.contains(own));
        facts
            .iter()
            .filter_map(|fact| match fact {
                AdapterFact::Named { crate_name, name, path, line, contract } if unheld(contract) => {
                    real.get(&(crate_name.as_str(), name.as_str())).map(|_real| {
                        Found::at(
                            *line,
                            format_args!("names {crate_name}::{name}, a port's real adapter"),
                            RealAdapters::FIX,
                        )
                        .in_file(RealAdapters::HEADLINE, path)
                    })
                }
                AdapterFact::Doubled { crate_name, name, path, line, contract } if unheld(contract) => {
                    ports.get(&(crate_name.as_str(), name.as_str())).map(|_port| {
                        let said =
                            format_args!("a test implements {crate_name}::{name}, a port's trait, outside its crate");
                        Found::at(*line, said, RealAdapters::DOUBLED).in_file(RealAdapters::HEADLINE, path)
                    })
                }
                AdapterFact::Named { .. }
                | AdapterFact::Doubled { .. }
                | AdapterFact::Real { .. }
                | AdapterFact::Port { .. } => None,
            })
            .collect()
    }
}
