use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;

use file_ports::Location;
use pipeline::{Gathered, Measure};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint};
use crate::model::{Macro, Module, Name, Restricted, Rooting, Use};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum ModuleFact {
    Declared { root: Arc<Location>, module: Vec<String> },
    Named(Naming),
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct ModuleFacts(Vec<ModuleFact>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    Crate,
    Below,
}

#[derive(Clone, Debug)]
pub(crate) struct Naming {
    root: Arc<Location>,
    from: Vec<String>,
    named: Vec<String>,
    anchor: Anchor,
    binds: Option<String>,
    spot: Spot,
}

#[derive(Clone, Debug)]
struct Spot {
    path: Arc<Location>,
    line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: Vec<String>,
    to: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Binding {
    module: Vec<String>,
    name: String,
}

#[derive(Debug, Default)]
struct Crate {
    modules: BTreeSet<Vec<String>>,
    bindings: BTreeMap<Binding, Naming>,
    namings: Vec<Naming>,
}

#[derive(Debug, Default)]
struct Edges(BTreeMap<Edge, Spot>);

#[derive(Debug)]
struct Shown<'module>(&'module [String]);

#[derive(Debug)]
pub(crate) struct ModuleCycles<'file> {
    source: &'file Source,
    open: Vec<Vec<String>>,
    facts: Gathered<ModuleFact>,
}

impl ModuleCycles<'_> {
    const CRATE: &'static str = "crate";
    const PARENT: &'static str = "super";
    const OWN: &'static str = "self";
    const FIX: &'static str =
        "move what they share into a module that names neither, or split the crate along the cycle";

    fn current(&self) -> Vec<String> {
        self.open.last().cloned().unwrap_or_default()
    }

    fn naming(&self, segments: &[String], binds: Option<String>, line: usize) -> Option<ModuleFact> {
        let from = self.current();
        let resolved = match segments.split_first() {
            Some((first, rest)) if first == ModuleCycles::CRATE => Some((rest.to_vec(), Anchor::Crate)),
            Some((first, rest)) if first == ModuleCycles::OWN => {
                Some((from.iter().chain(rest).cloned().collect(), Anchor::Crate))
            }
            Some((first, _)) if first == ModuleCycles::PARENT => {
                let climbed = segments.iter().take_while(|segment| *segment == ModuleCycles::PARENT).count();
                from.len().checked_sub(climbed).map(|kept| {
                    let base = from.iter().take(kept);
                    (base.chain(segments.iter().skip(climbed)).cloned().collect(), Anchor::Crate)
                })
            }
            Some(_) => Some((from.iter().chain(segments).cloned().collect(), Anchor::Below)),
            None => None,
        };
        resolved.map(|(named, anchor)| {
            ModuleFact::Named(Naming {
                root: Arc::clone(self.source.module().crate_root()),
                from: from.clone(),
                named,
                anchor,
                binds,
                spot: Spot { path: Arc::clone(self.source.shown()), line },
            })
        })
    }
}

impl Naming {
    fn target(&self, modules: &BTreeSet<Vec<String>>) -> Option<Vec<String>> {
        let floor = match self.anchor {
            Anchor::Crate => 0,
            Anchor::Below => self.from.len() + 1,
        };
        (floor..=self.named.len())
            .rev()
            .filter_map(|length| self.named.get(..length))
            .find(|prefix| modules.contains(*prefix))
            .map(<[String]>::to_vec)
    }

    fn item(&self, module: &[String]) -> Option<Binding> {
        self.named.get(module.len()).map(|name| Binding { module: module.to_vec(), name: name.clone() })
    }
}

impl Crate {
    fn resolved(&self, naming: &Naming) -> Option<Vec<String>> {
        let start = naming.target(&self.modules).map(|target| (naming, target));
        let steps = iter::successors(Some(start), |step| {
            let (current, target) = step.as_ref()?;
            let alias = current.item(target).and_then(|item| self.bindings.get(&item))?;
            Some(alias.target(&self.modules).map(|next| (alias, next)))
        });
        steps.take(self.bindings.len() + 1).last().flatten().map(|(_, target)| target)
    }

    fn edges(&self) -> Edges {
        let walked = self.namings.iter().filter_map(|naming| {
            let to = self.resolved(naming).filter(|target| *target != naming.from)?;
            Some((Edge { from: naming.from.clone(), to }, naming.spot.clone()))
        });
        let mut found: Vec<(Edge, Spot)> = walked.collect();
        found.reverse();
        Edges(found.into_iter().collect())
    }

    fn found(&self) -> Vec<Finding> {
        let edges = self.edges();
        let onward = edges.onward();
        let reaches: BTreeMap<&[String], BTreeSet<&[String]>> =
            self.modules.iter().map(|module| (module.as_slice(), Edges::reach(&onward, module))).collect();
        let cycles: BTreeSet<BTreeSet<Vec<String>>> = reaches
            .iter()
            .filter(|(module, reached)| reached.contains(*module))
            .map(|(module, reached)| {
                let back = |other: &&&[String]| reaches.get(**other).is_some_and(|known| known.contains(*module));
                reached.iter().filter(back).map(|other| other.to_vec()).collect()
            })
            .collect();
        cycles.iter().filter_map(|cycle| edges.cycle(cycle)).collect()
    }
}

impl Edges {
    fn onward(&self) -> BTreeMap<&[String], Vec<&[String]>> {
        Measure::total(self.0.keys().map(|edge| BTreeMap::from([(edge.from.as_slice(), vec![edge.to.as_slice()])])))
    }

    fn reach<'edge>(onward: &BTreeMap<&[String], Vec<&'edge [String]>>, start: &[String]) -> BTreeSet<&'edge [String]> {
        let first: BTreeSet<&[String]> = onward.get(start).into_iter().flatten().copied().collect();
        let grown = iter::successors(Some(first), |known| {
            let next: BTreeSet<&[String]> =
                known.iter().flat_map(|module| onward.get(*module).into_iter().flatten().copied()).collect();
            let fresh: Vec<&[String]> = next.difference(known).copied().collect();
            fresh.first().map(|_| known.iter().copied().chain(fresh.iter().copied()).collect())
        });
        grown.last().unwrap_or_default()
    }

    fn cycle(&self, cycle: &BTreeSet<Vec<String>>) -> Option<Finding> {
        let inside: Vec<(&Edge, &Spot)> =
            self.0.iter().filter(|(edge, _)| cycle.contains(&edge.from) && cycle.contains(&edge.to)).collect();
        let modules: Vec<String> = cycle.iter().map(|module| Shown(module).path()).collect();
        let uses: Vec<String> = inside
            .iter()
            .map(|(edge, spot)| {
                let [from, to] = [&edge.from, &edge.to].map(|module| Shown(module).path());
                format!("{from} names {to} at {}:{}", spot.path.display(), spot.line)
            })
            .collect();
        inside.first().map(|(_, spot)| {
            let problem = format_args!("modules {} import each other: {}", modules.join(", "), uses.join(", "));
            Found::at(spot.line, problem, ModuleCycles::FIX).in_file(ModuleCycles::HEADLINE, &spot.path)
        })
    }
}

impl Shown<'_> {
    fn path(&self) -> String {
        [ModuleCycles::CRATE].into_iter().chain(self.0.iter().map(String::as_str)).collect::<Vec<&str>>().join("::")
    }
}

impl Hooks for ModuleCycles<'_> {
    fn module(&mut self, module: Module<'_>) -> Descent {
        let inline = module.items().map(|_| {
            let child: Vec<String> = self.current().into_iter().chain([module.name().text()]).collect();
            let declared =
                ModuleFact::Declared { root: Arc::clone(self.source.module().crate_root()), module: child.clone() };
            self.facts.gathering(vec![declared]);
            child
        });
        self.open.joining(vec![inline.unwrap_or_else(|| self.current())]);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.open.pop();
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let rooted = Some(item).filter(|used| used.rooting() == Rooting::Relative);
        let leaves = rooted.map_or_default(Use::leaves);
        let namings: Vec<ModuleFact> = leaves
            .iter()
            .filter_map(|leaf| {
                let end = leaf.end().original.filter(|ident| *ident != ModuleCycles::OWN);
                let last = end.or_else(|| leaf.path().last().copied());
                let own = leaf.end().original.filter(|ident| *ident == ModuleCycles::OWN);
                let renamed = leaf.end().bound.filter(|ident| *ident != ModuleCycles::OWN);
                let bound = renamed.or(own.and(leaf.path().last().copied()));
                let line = last.map_or(item.line(), Name::line);
                let segments: Vec<String> = leaf.path().iter().copied().chain(end).map(Name::text).collect();
                self.naming(&segments, bound.map(Name::text), line)
            })
            .collect();
        self.facts.gathering(namings);
        Descent::Over
    }

    fn path(&mut self, path: crate::model::Path<'_>) -> Descent {
        let segments = path.spelled();
        let qualified = Some(&segments).filter(|spelled| path.rooting() == Rooting::Relative && spelled.len() > 1);
        let line = path.names().next().map_or(0, Name::line);
        let naming = qualified.and_then(|spelled| self.naming(spelled, None, line));
        self.facts.gathering(Vec::from_iter(naming));
        Descent::Into
    }

    fn restricted(&mut self, _: Restricted<'_>) -> Descent {
        Descent::Over
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for ModuleCycles<'file> {
    const HEADLINE: &'static str = "modules inside a crate never import each other in a cycle";

    type Fact = ModuleFacts;

    fn new(source: &'file Source) -> ModuleCycles<'file> {
        let module = source.module();
        let declared = ModuleFact::Declared { root: Arc::clone(module.crate_root()), module: module.names().to_vec() };
        let facts = Gathered::from_iter([declared]);
        ModuleCycles { source, open: vec![module.names().to_vec()], facts }
    }

    fn fact(self, _: &'file Source) -> ModuleFacts {
        ModuleFacts(self.facts.into_iter().collect())
    }
}

impl Fact for ModuleFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let (declared, named): (Vec<ModuleFact>, Vec<ModuleFact>) =
            self.0.into_iter().partition(|fact| matches!(fact, ModuleFact::Declared { .. }));
        let modules: BTreeMap<Arc<Location>, BTreeSet<Vec<String>>> =
            Measure::total(declared.into_iter().filter_map(|fact| match fact {
                ModuleFact::Declared { root, module } => Some(BTreeMap::from([(root, BTreeSet::from([module]))])),
                ModuleFact::Named(_) => None,
            }));
        let namings: BTreeMap<Arc<Location>, Vec<Naming>> =
            Measure::total(named.into_iter().filter_map(|fact| match fact {
                ModuleFact::Named(naming) => Some(BTreeMap::from([(Arc::clone(&naming.root), vec![naming])])),
                ModuleFact::Declared { .. } => None,
            }));
        let crates = namings.into_iter().filter_map(|(root, inside)| {
            let known = modules.get(&root)?;
            let bound = inside.iter().filter_map(|naming| {
                let binds = naming.binds.clone()?;
                Some((Binding { module: naming.from.clone(), name: binds }, naming.clone()))
            });
            Some(Crate { modules: known.clone(), bindings: bound.collect(), namings: inside })
        });
        crates.flat_map(|home| home.found()).collect()
    }
}
