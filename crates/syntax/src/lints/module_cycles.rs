use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;

use file_ports::Location;
use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim, Claims, Grain, Item, Kin, Kind, Mark, Relation, Written};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint};
use crate::model::{Macro, Module, Name, Path, Reach, Restricted, Spelling, Taken, Use};
use crate::named::Named;
use crate::resolved::{Resolved, Row};
use crate::source::{Opened, Source};
use crate::workspace::Package;

#[derive(Clone, Debug)]
struct Naming {
    from: Vec<Named>,
    named: Vec<Named>,
    spot: Spot,
}

#[derive(Clone, Debug)]
enum Binding {
    Named(Named),
    Whole,
    Nothing,
}

#[derive(Clone, Debug)]
struct Spot {
    path: Arc<Location>,
    line: Line,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: Vec<Named>,
    to: Vec<Named>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Crate {
    modules: BTreeSet<Vec<Named>>,
    namings: Gathered<Naming>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Crates(BTreeMap<Item, Crate>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Declared,
    Named,
}

#[derive(Debug, Default)]
struct Edges(BTreeMap<Edge, Spot>);

#[derive(Debug)]
pub(crate) struct ModuleCycles<'file> {
    source: &'file Source,
    opened: Opened<'file>,
    claims: Gathered<Claim>,
}

impl ModuleCycles<'_> {
    const FIX: &'static str =
        "move what they share into a module that names neither, or split the crate along the cycle";

    fn alias(&self, binds: Binding) -> Option<Item> {
        match binds {
            Binding::Named(name) => Some(self.opened.item(Kind::Term, &[name])),
            Binding::Whole => Some(self.opened.item(Kind::Module, &[]).marking(Mark::UsedWhole)),
            Binding::Nothing => None,
        }
    }

    fn named(&self, spelling: &Spelling, binds: Binding, reach: Reach) -> Vec<Claim> {
        let line = spelling.line;
        let claims = self.opened.spelling(spelling.rooting, &spelling.names).map(|reached| {
            let item = self.source.item(Kind::Term, &reached.names);
            let anchor = Anchor::Written(reached.writing);
            let naming = |module: Item| Claim::new(module, Relation::Names(anchor), item.clone(), line);
            let module = self.opened.item(Kind::Module, &[]);
            let shown = Some(reach).filter(|held| *held == Reach::Exported);
            let exported = shown.map(|_shown| naming(module.marking(Mark::Exported)));
            let bound = self.alias(binds).map(|alias| Claim::new(alias, Relation::Binds(anchor), item.clone(), line));
            [naming(module)].into_iter().chain(exported).chain(bound).collect::<Vec<Claim>>()
        });
        claims.unwrap_or_default()
    }
}

impl Naming {
    fn of(resolved: &Resolved, row: &Row, spot: Spot) -> Option<Naming> {
        let (naming, reached) = (resolved.item(row.subject), resolved.item(row.object));
        let within = naming.kind() == Kind::Module && naming.kin(reached) == Kin::Own;
        let rooted = within && naming.crated(Grain::Rooted) == reached.crated(Grain::Rooted);
        let from = naming.spelled(Grain::Rooted);
        rooted.then(|| Naming { from, named: reached.inside(), spot })
    }
}

impl Crate {
    fn edges(&self) -> Edges {
        let walked = self.namings.iter().filter_map(|naming| {
            let to = Some(naming.named.clone()).filter(|target| *target != naming.from)?;
            Some((Edge { from: naming.from.clone(), to }, naming.spot.clone()))
        });
        let mut found: Vec<(Edge, Spot)> = walked.collect();
        found.reverse();
        Edges(found.into_iter().collect())
    }

    fn found(&self) -> Vec<Finding> {
        let edges = self.edges();
        let onward = edges.onward();
        let reaches: BTreeMap<&[Named], BTreeSet<&[Named]>> =
            self.modules.iter().map(|module| (module.as_slice(), Edges::reach(&onward, module))).collect();
        let cycles: BTreeSet<BTreeSet<Vec<Named>>> = reaches
            .iter()
            .filter(|(module, reached)| reached.contains(*module))
            .map(|(module, reached)| {
                let back = |other: &&&[Named]| reaches.get(**other).is_some_and(|known| known.contains(*module));
                reached.iter().filter(back).map(|other| other.to_vec()).collect()
            })
            .collect();
        cycles.iter().filter_map(|cycle| edges.cycle(cycle)).collect()
    }
}

impl Edges {
    fn onward(&self) -> BTreeMap<&[Named], Vec<&[Named]>> {
        Measure::total(self.0.keys().map(|edge| BTreeMap::from([(edge.from.as_slice(), vec![edge.to.as_slice()])])))
    }

    fn reach<'edge>(onward: &BTreeMap<&[Named], Vec<&'edge [Named]>>, start: &[Named]) -> BTreeSet<&'edge [Named]> {
        let first: BTreeSet<&[Named]> = onward.get(start).into_iter().flatten().copied().collect();
        let grown = iter::successors(Some(first), |known| {
            let next: BTreeSet<&[Named]> =
                known.iter().flat_map(|module| onward.get(*module).into_iter().flatten().copied()).collect();
            let fresh: Vec<&[Named]> = next.difference(known).copied().collect();
            fresh.first().map(|_| known.iter().copied().chain(fresh.iter().copied()).collect())
        });
        grown.last().unwrap_or_default()
    }

    fn shown(module: &[Named]) -> String {
        [Written::CRATE].into_iter().chain(module.iter().map(Named::read)).collect::<Vec<&str>>().join("::")
    }

    fn cycle(&self, cycle: &BTreeSet<Vec<Named>>) -> Option<Finding> {
        let inside: Vec<(&Edge, &Spot)> =
            self.0.iter().filter(|(edge, _)| cycle.contains(&edge.from) && cycle.contains(&edge.to)).collect();
        let modules: Vec<String> = cycle.iter().map(|module| Edges::shown(module)).collect();
        let uses: Vec<String> = inside
            .iter()
            .map(|(edge, spot)| {
                let [from, to] = [&edge.from, &edge.to].map(|module| Edges::shown(module));
                format!("{from} names {to} at {}:{}", spot.path.display(), spot.line)
            })
            .collect();
        inside.first().map(|(_, spot)| {
            let problem = format_args!("modules {} import each other: {}", modules.join(", "), uses.join(", "));
            spot.line.found(problem, ModuleCycles::FIX).in_file(ModuleCycles::HEADLINE, &spot.path)
        })
    }
}

impl Hooks for ModuleCycles<'_> {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Use, Node::Path, Node::Restricted, Node::Macro]);

    fn module(&mut self, module: Module<'_>) -> Descent {
        let inline = self.opened.entered(module);
        let declared = inline.map(|child| self.source.states(Relation::Declares, child, module.name().line()));
        self.claims.gathering(Vec::from_iter(declared));
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.opened.left();
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let namings: Vec<Claim> = item
            .leaves()
            .iter()
            .flat_map(|leaf| {
                let binds = match leaf.taken {
                    Taken::Whole => Binding::Whole,
                    Taken::Named => leaf.bound().map(Name::text).map_or(Binding::Nothing, Binding::Named),
                };
                self.named(&leaf.spelling(item), binds, item.visibility().reach())
            })
            .collect();
        self.claims.gathering(namings);
        Descent::Over
    }

    fn path(&mut self, path: Path<'_>) -> Descent {
        let qualified = Some(Spelling::from(path)).filter(|spelling| spelling.names.len() > 1);
        let naming = qualified.map_or_default(|spelling| self.named(&spelling, Binding::Nothing, Reach::Internal));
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

    fn new(source: &'file Source) -> ModuleCycles<'file> {
        let opened = source.opened();
        let declared = source.states(Relation::Declares, opened.item(Kind::Module, &[]), Line::default());
        ModuleCycles { source, opened, claims: Gathered::from_iter([declared]) }
    }
}

impl<'file> Graph<'file> for ModuleCycles<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        Crates::of(graph).found()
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
            let spot = Spot { path: Arc::clone(&resolved.filing(row.file).path), line: row.line };
            match pass {
                Pass::Declared => (object.kind() == Kind::Module).then(|| {
                    let declared =
                        Crate { modules: BTreeSet::from([object.spelled(Grain::Rooted)]), ..Crate::default() };
                    (object.crated(Grain::Rooted), declared)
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
            Pass::Named => Relation::Names(Anchor::Known),
        }
    }
}
