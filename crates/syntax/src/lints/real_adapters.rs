use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;
use variant_ports::Enumerated;

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint};
use crate::model::{Expr, ExprKind, Impl, Macro, Name, Struct, Trait, Use};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum AdapterFact {
    Real {
        crate_name: String,
        name: String,
    },
    Named {
        crate_name: String,
        name: String,
        path: Arc<Location>,
        line: usize,
        contract: Option<String>,
        root: Arc<Location>,
    },
    Rooted {
        root: Arc<Location>,
    },
    Port {
        crate_name: String,
        name: String,
    },
    Doubled {
        crate_name: String,
        name: String,
        path: Arc<Location>,
        line: usize,
        contract: Option<String>,
    },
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

#[derive(strum::VariantArray, strum::IntoStaticStr, Clone, Copy, Debug)]
enum Mark {
    Real,
    Ask,
}

impl Mark {
    fn text(self) -> &'static str {
        self.into()
    }

    fn fact(self, crate_name: String, name: String) -> AdapterFact {
        match self {
            Mark::Real => AdapterFact::Real { crate_name, name },
            Mark::Ask => AdapterFact::Port { crate_name, name },
        }
    }
}

impl RealAdapters<'_> {
    const DERIVE: &'static str = "derive";
    const SERVE: &'static str = "Serve";
    const FIX: &'static str = "build over a double here, and wire the real adapter in a program's root: a binary's main.rs, a proc macro's lib.rs, or a test target that runs its own package's binary";
    const DOUBLED: &'static str = "record the input and feed it through the production pipeline";

    fn doubled(&self, item: Impl<'_>) -> Option<AdapterFact> {
        Some(self.source.place()).filter(|place| *place == Place::Tests)?;
        let implemented = item.implemented()?;
        let served = implemented.last().filter(|last| last.name() == RealAdapters::SERVE);
        let trait_path = served.and_then(|serve| serve.types().next()?.path()).unwrap_or(implemented);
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

    fn marked(item: Impl<'_>, mark: Mark) -> Option<Name<'_>> {
        item.implemented()?.names().next_back().filter(|implemented| *implemented == mark.text())?;
        item.ty().path()?.names().next_back()
    }

    fn ported(&self) -> impl Iterator<Item = Mark> + use<> {
        self.source.ported().map_or(&[][..], |_ported| Mark::VARIANTS).iter().copied()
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
            root: Arc::clone(self.source.module().crate_root()),
        })
    }
}

impl Hooks for RealAdapters<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let doubled = self.doubled(item);
        let marked = self
            .ported()
            .filter_map(|mark| RealAdapters::marked(item, mark).map(|name| mark.fact(crate_name.clone(), name.text())));
        self.facts.extend(marked.chain(doubled));
        Descent::Into
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let derived = item.attributes().derives(RealAdapters::DERIVE);
        let marked = self
            .ported()
            .filter(|mark| derived.iter().any(|derive| *derive == mark.text()))
            .map(|mark| mark.fact(crate_name.clone(), item.name().text()));
        self.facts.extend(marked);
        Descent::Into
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let port = self.source.ported().map(|_ported| AdapterFact::Port { crate_name, name: item.name().text() });
        self.facts.extend(port);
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

    fn expr(&mut self, node: Expr<'_>) -> Descent {
        let rooted = match node.kind() {
            ExprKind::Macro(invoked) => self.source.own_binary(invoked),
            _ => None,
        };
        self.facts.extend(rooted.map(|root| AdapterFact::Rooted { root: Arc::clone(root) }));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for RealAdapters<'file> {
    const HEADLINE: &'static str = "a port's real adapter is named, and its traits implemented in tests, only in a program's root, its own port crate's tests, and the contract tests of a real adapter built over it";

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
                AdapterFact::Named { .. }
                | AdapterFact::Port { .. }
                | AdapterFact::Doubled { .. }
                | AdapterFact::Rooted { .. } => None,
            })
            .collect();
        let ports: BTreeSet<(&str, &str)> = facts
            .iter()
            .filter_map(|fact| match fact {
                AdapterFact::Port { crate_name, name } => Some((crate_name.as_str(), name.as_str())),
                AdapterFact::Named { .. }
                | AdapterFact::Real { .. }
                | AdapterFact::Doubled { .. }
                | AdapterFact::Rooted { .. } => None,
            })
            .collect();
        let rooted: BTreeSet<&Location> = facts
            .iter()
            .filter_map(|fact| match fact {
                AdapterFact::Rooted { root } => Some(&**root),
                AdapterFact::Named { .. }
                | AdapterFact::Real { .. }
                | AdapterFact::Doubled { .. }
                | AdapterFact::Port { .. } => None,
            })
            .collect();
        let holders: BTreeSet<&str> = real.iter().map(|(crate_name, _name)| *crate_name).collect();
        let unheld = |contract: &Option<String>| contract.as_deref().is_none_or(|own| !holders.contains(own));
        facts
            .iter()
            .filter_map(|fact| match fact {
                AdapterFact::Named { crate_name, name, path, line, contract, root }
                    if unheld(contract) && !rooted.contains(&**root) =>
                {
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
                            format_args!("a test fills {crate_name}::{name}, a port's trait or op, outside its crate");
                        Found::at(*line, said, RealAdapters::DOUBLED).in_file(RealAdapters::HEADLINE, path)
                    })
                }
                AdapterFact::Named { .. }
                | AdapterFact::Doubled { .. }
                | AdapterFact::Real { .. }
                | AdapterFact::Port { .. }
                | AdapterFact::Rooted { .. } => None,
            })
            .collect()
    }
}
