use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;

use file_ports::Location;
use newtype::Wrapping;
use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim, Claims, Grain, Item, Kind, Mark, Relation, Written};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Graph, Lint};
use crate::model::{Macro, Module, Name, Restricted, Rooting, Taken, Use};
use crate::resolved::{Resolved, Row};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug)]
struct Naming {
    from: Vec<String>,
    named: Vec<String>,
    floor: usize,
    spot: Spot,
}

#[derive(Clone, Debug)]
enum Binding {
    Named(String),
    Whole,
    Nothing,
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

pipeline::measured! {
    #[derive(Debug)]
    struct Crate {
        modules: BTreeSet<Vec<String>>,
        namings: Gathered<Naming>,
    }
}

pipeline::measured! {
    #[derive(Debug)]
    struct Crates(BTreeMap<Item, Crate>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Declared,
    Named,
}

#[derive(Debug, Default)]
struct Edges(BTreeMap<Edge, Spot>);

#[derive(Debug)]
struct Shown<'module>(&'module [String]);

#[derive(Debug)]
pub(crate) struct ModuleCycles<'file> {
    source: &'file Source,
    open: Vec<Vec<String>>,
    claims: Gathered<Claim>,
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

    fn krate(&self) -> String {
        self.source.package().crate_name()
    }

    fn item(&self, kind: Kind, within: &[String]) -> Item {
        Item::rooted(kind, &self.krate(), self.source.module().crate_root(), within)
    }

    fn declared(&self, within: &[String], line: usize) -> Claim {
        let file = Item::file(&self.krate(), self.source.shown());
        Claim::new(file, Relation::Declares, self.item(Kind::Module, within), line)
    }

    fn written(&self, rooting: Rooting, segments: &[String]) -> Option<Written> {
        let from = self.current();
        match rooting {
            Rooting::Global => Some(Written::of(segments.to_vec(), Anchor::Known)),
            Rooting::Relative => match segments.split_first() {
                Some((first, rest)) if first == ModuleCycles::CRATE => Some(Written::of(rest.to_vec(), Anchor::Rooted)),
                Some((first, rest)) if first == ModuleCycles::OWN => {
                    Some(Written::of(from.iter().chain(rest).cloned().collect(), Anchor::Rooted))
                }
                Some((first, _)) if first == ModuleCycles::PARENT => {
                    let climbed = segments.iter().take_while(|segment| *segment == ModuleCycles::PARENT).count();
                    from.len().checked_sub(climbed).map(|kept| {
                        let base = from.iter().take(kept);
                        let names = base.chain(segments.iter().skip(climbed)).cloned().collect();
                        Written::of(names, Anchor::Rooted)
                    })
                }
                Some(_) => Some(Written::of(segments.to_vec(), Anchor::Below)),
                None => None,
            },
        }
    }

    fn alias(&self, binds: Binding) -> Option<Item> {
        let from = self.current();
        match binds {
            Binding::Named(name) => {
                let alias: Vec<String> = from.iter().cloned().chain([name]).collect();
                Some(self.item(Kind::Term, &alias))
            }
            Binding::Whole => Some(self.item(Kind::Module, &from).marking(Mark::UsedWhole)),
            Binding::Nothing => None,
        }
    }

    fn naming(&self, rooting: Rooting, segments: &[String], binds: Binding, line: usize) -> Vec<Claim> {
        let from = self.current();
        let written = self.written(rooting, segments);
        let claims = written.map(|reach| {
            let reached = reach.item(Kind::Term, &self.krate());
            let names =
                Claim::new(self.item(Kind::Module, &from), Relation::Names(reach.anchor), reached.clone(), line);
            let bound = self.alias(binds).map(|alias| Claim::new(alias, Relation::Binds(reach.anchor), reached, line));
            [names].into_iter().chain(bound).collect::<Vec<Claim>>()
        });
        claims.unwrap_or_default()
    }
}

impl Naming {
    fn of(resolved: &Resolved, row: &Row, spot: Spot) -> Option<Naming> {
        let from = resolved.item(row.subject).kinded(Kind::Module)?.spelled(Grain::Rooted);
        let written = resolved.item(row.object).spelled(Grain::Whole);
        match row.relation.anchor()? {
            Anchor::Rooted => Some(Naming { from, named: written, floor: 0, spot }),
            Anchor::Below => {
                let floor = from.len() + 1;
                let named = from.iter().cloned().chain(written).collect();
                Some(Naming { from, named, floor, spot })
            }
            Anchor::Known => None,
        }
    }

    fn target(&self, modules: &BTreeSet<Vec<String>>) -> Option<Vec<String>> {
        (self.floor..=self.named.len())
            .rev()
            .filter_map(|length| self.named.get(..length))
            .find(|prefix| modules.contains(*prefix))
            .map(<[String]>::to_vec)
    }
}

impl Crate {
    fn edges(&self) -> Edges {
        let walked = self.namings.iter().filter_map(|naming| {
            let to = naming.target(&self.modules).filter(|target| *target != naming.from)?;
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
            self.claims.gathering(vec![self.declared(&child, module.name().line())]);
            child
        });
        self.open.joining(vec![inline.unwrap_or_else(|| self.current())]);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.open.pop();
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let namings: Vec<Claim> = item
            .leaves()
            .iter()
            .flat_map(|leaf| {
                let end = leaf.end().original.filter(|ident| *ident != ModuleCycles::OWN);
                let last = end.or_else(|| leaf.path().last().copied());
                let own = leaf.end().original.filter(|ident| *ident == ModuleCycles::OWN);
                let renamed = leaf.end().bound.filter(|ident| *ident != ModuleCycles::OWN);
                let bound = renamed.or(own.and(leaf.path().last().copied()));
                let line = last.map_or(item.line(), Name::line);
                let segments: Vec<String> = leaf.path().iter().copied().chain(end).map(Name::text).collect();
                let binds = match leaf.taken() {
                    Taken::Whole => Binding::Whole,
                    Taken::Named => bound.map(Name::text).map_or(Binding::Nothing, Binding::Named),
                };
                self.naming(item.rooting(), &segments, binds, line)
            })
            .collect();
        self.claims.gathering(namings);
        Descent::Over
    }

    fn path(&mut self, path: crate::model::Path<'_>) -> Descent {
        let segments = path.spelled();
        let qualified = Some(&segments).filter(|spelled| spelled.len() > 1);
        let line = path.names().next().map_or(0, Name::line);
        let naming = qualified.map_or_default(|spelled| self.naming(path.rooting(), spelled, Binding::Nothing, line));
        self.claims.gathering(naming);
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

    type Fact = Findings;

    fn new(source: &'file Source) -> ModuleCycles<'file> {
        let module = source.module();
        let mut lint = ModuleCycles { source, open: vec![module.names().to_vec()], claims: Gathered::default() };
        let declared = lint.declared(module.names(), 0);
        lint.claims.gathering(vec![declared]);
        lint
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }
}

impl<'file> Graph<'file> for ModuleCycles<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        Crates::of(resolved).found()
    }
}

impl Crates {
    fn of(resolved: &Resolved) -> Crates {
        let passes = [Pass::Declared, Pass::Named];
        let read = passes.into_iter().map(|pass| Crates::absorbed(resolved, pass));
        Measure::total(read)
    }

    fn absorbed(resolved: &Resolved, pass: Pass) -> Crates {
        let held = resolved.stated(pass.relation()).filter_map(|row| {
            let (named, object) = (resolved.item(row.subject), resolved.item(row.object));
            let spot = Spot { path: Arc::clone(&resolved.filing(row.file).path), line: *row.line.inner() };
            match pass {
                Pass::Declared => object.kinded(Kind::Module).map(|module| {
                    let declared =
                        Crate { modules: BTreeSet::from([module.spelled(Grain::Rooted)]), ..Crate::default() };
                    (module.crated(Grain::Rooted), declared)
                }),
                Pass::Named => Naming::of(resolved, row, spot).map(|naming| {
                    let found = Crate { namings: Gathered::from_iter([naming]), ..Crate::default() };
                    (named.crated(Grain::Rooted), found)
                }),
            }
        });
        Crates(Measure::total(held.map(|(krate, inside)| BTreeMap::from([(krate, inside)]))))
    }

    fn found(&self) -> Vec<Finding> {
        self.0.values().flat_map(Crate::found).collect()
    }
}

impl Pass {
    fn relation(self) -> Relation {
        match self {
            Pass::Declared => Relation::Declares,
            Pass::Named => Relation::Names(Anchor::Rooted),
        }
    }
}
