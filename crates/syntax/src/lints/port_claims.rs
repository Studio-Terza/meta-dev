use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::{mem, slice};

use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim as Stated, Claims, Grain, Item, Kind, Mark, Place, Relation, Step};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Known;
use crate::lint::{Graph, Lint};
use crate::model::{Attribute, Constant, Expr, ExprKind, LiteralKind, Macro, Path};
use crate::program::Program;
use crate::resolved::{Filing, Id, Resolved};
use crate::source::Source;
use crate::workspace::{Claim, Claimed, Package};

#[derive(Debug, Default)]
pub(crate) struct PortClaims {
    protocols: BTreeSet<String>,
    programs: Gathered<Named>,
    constants: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
enum Named {
    Text(String),
    Constant(String),
}

#[derive(Clone, Copy, Debug)]
struct Marker {
    attribute: Known,
    key: Known,
}

#[derive(Clone, Copy, Debug)]
struct Use {
    namer: Id,
    place: Place,
}

#[derive(Debug)]
struct Seen<'graph> {
    graph: &'graph Resolved,
    used: BTreeMap<&'graph Item, BTreeMap<Id, Vec<Use>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overlap {
    Shared,
    Apart,
}

impl Marker {
    const PROGRAM: Marker = Marker { attribute: Known::Request, key: Known::Program };
    const PROTOCOL: Marker = Marker { attribute: Known::Protocol, key: Known::Name };

    fn named(self, attribute: Attribute<'_>) -> Option<Named> {
        attribute.known()?.only(self.attribute)?;
        attribute.assigned(self.key, Named::of)
    }
}

impl Named {
    fn of(value: Expr<'_>) -> Option<Named> {
        match value.kind() {
            ExprKind::Lit(literal) => match literal.kind() {
                LiteralKind::Text(text) => Some(Named::Text(text.value)),
                LiteralKind::Integer(_) | LiteralKind::Flag | LiteralKind::Other => None,
            },
            ExprKind::Path(path) => path.names().next_back().map(|last| Named::Constant(last.text())),
            _ => None,
        }
    }

    fn text(&self, constants: &BTreeMap<String, String>) -> Option<String> {
        match self {
            Named::Text(text) => Some(text.clone()),
            Named::Constant(name) => constants.get(name).cloned(),
        }
    }
}

impl PortClaims {
    const FIX: &'static str = "name what the port claims in its shipped code, or drop the claim";
    const SOLE: &'static str = "keep each foreign interface in one port crate, and have the others use that port";
}

impl Hooks for PortClaims {
    const READS: Nodes = Nodes::of(&[Node::Attribute, Node::Constant, Node::Macro]);

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        self.programs.gathering(Vec::from_iter(Marker::PROGRAM.named(attribute)));
        let protocol = Marker::PROTOCOL.named(attribute).and_then(|named| named.text(&BTreeMap::new()));
        self.protocols.joining(BTreeSet::from_iter(protocol));
        Descent::Into
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        let text = match Named::of(constant.value()) {
            Some(Named::Text(text)) => Some(text),
            Some(Named::Constant(_)) | None => None,
        };
        let earlier = mem::take(&mut self.constants);
        self.constants = earlier.into_iter().chain(text.map(|found| (constant.name().text(), found))).collect();
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for PortClaims {
    const HEADLINE: &'static str =
        "a port names every crate, program, std item and protocol it claims to own, and no other crate holds it";

    fn new(_: &'file Source) -> PortClaims {
        PortClaims::default()
    }
}

impl<'file> Graph<'file> for PortClaims {
    fn claimed(&self, source: &'file Source) -> Claims {
        let programs = self.programs.iter().filter_map(|named| named.text(&self.constants));
        let ran = programs.map(|name| source.item(Kind::Program, slice::from_ref(&name)));
        let spoken = self.protocols.iter().map(|name| source.item(Kind::Protocol, slice::from_ref(name)));
        let whole = source.item(Kind::Crate, &[]);
        let naming = Relation::Names(Anchor::Known);
        Claims::of(ran.chain(spoken).map(|named| Stated::new(whole.clone(), naming, named, Line::default())))
    }

    fn judged(graph: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        let seen = Seen::of(graph);
        let judged = packages.iter().flat_map(|package| {
            let unnamed =
                package.claims.iter().filter(|claim| !seen.naming(package, claim).any(|place| place == Place::Shipped));
            let unverified = unnamed.map(|claim| {
                let kind: &str = claim.claimed.into();
                claim.line.found(format_args!("claims {kind} {} but never names it", claim.name), PortClaims::FIX)
            });
            let shared = package.claims.iter().filter_map(|claim| {
                let holders = seen.holders(claim, packages);
                let kind: &str = claim.claimed.into();
                let listed = holders.join(", ");
                let said = format_args!("{kind} {} is held by {listed}", claim.name);
                holders.get(1).map(|_second| claim.line.found(said, PortClaims::SOLE))
            });
            unverified.chain(shared).map(|each| package.flagged(PortClaims::HEADLINE, each))
        });
        judged.collect()
    }
}

impl PortClaims {
    pub(crate) fn heard(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let heard = program.bodies.heard().flat_map(|speech| {
            let own = &speech.filing.krate;
            let foreign = speech.claims.iter().filter(|claim| claim.object.sibling(own).is_none());
            foreign.flat_map(|uttered| {
                let others = packages.iter().filter(|package| package.krate() != *own);
                let held = others.flat_map(|package| package.claims.iter().map(move |claim| (package, claim)));
                let met = held.filter(|(_package, claim)| claim.spoken(uttered).is_some());
                met.map(|(package, claim)| {
                    let said = format_args!("names {}, which {} claims", claim.name, package.name);
                    uttered.line.found(said, PortClaims::SOLE).in_file(PortClaims::HEADLINE, &speech.filing.path)
                })
            })
        });
        heard.collect()
    }
}

impl<'graph> Seen<'graph> {
    fn of(graph: &'graph Resolved) -> Seen<'graph> {
        let named = graph.stated(Relation::Names(Anchor::Known)).chain(graph.stated(Relation::Binds(Anchor::Known)));
        let outward = named.filter(|row| {
            let reached = graph.item(row.object);
            let own = reached.sibling(&graph.filing(row.file).krate);
            own.is_none() || matches!(reached.kind(), Kind::Program | Kind::Protocol)
        });
        let used = outward.map(|row| {
            let Filing { krate, place, .. } = graph.filing(row.file);
            BTreeMap::from([(krate, BTreeMap::from([(row.object, vec![Use { namer: row.subject, place: *place }])]))])
        });
        Seen { graph, used: Measure::total(used) }
    }

    fn naming(&self, package: &Package, claim: &Claim) -> impl Iterator<Item = Place> {
        let used = self.used.get(&package.krate()).into_iter().flatten();
        used.flat_map(|(named, uses)| {
            let reached = self.graph.item(*named);
            let met = uses.iter().filter(|held| claim.meets(self.graph.item(held.namer), reached).is_some());
            met.map(|held| held.place)
        })
    }

    fn holders(&self, claim: &Claim, packages: &[Arc<Package>]) -> Vec<String> {
        let named = |package: &Package| match claim.claimed {
            Claimed::Crates => None,
            Claimed::Programs | Claimed::Protocols => self.naming(package, claim).next(),
        };
        let holding = |package: &&Arc<Package>| {
            package.claims.iter().any(|own| Overlap::of(own, claim) == Overlap::Shared) || named(package).is_some()
        };
        packages.iter().filter(holding).map(|package| package.name.clone()).collect()
    }
}

impl Claim {
    fn spoken<'item>(&self, stated: &'item Stated) -> Option<&'item Item> {
        match self.claimed {
            Claimed::Crates | Claimed::Programs => None,
            Claimed::Protocols => self.meets(&stated.subject, &stated.object),
        }
    }

    fn meets<'item>(&self, subject: &Item, named: &'item Item) -> Option<&'item Item> {
        self.reaches(named).or_else(|| {
            subject.holds(Mark::UsedWhole)?;
            let krate = named.crated(Grain::Whole).shown().to_owned();
            let glob: Vec<String> = [krate].into_iter().chain(named.spelled(Grain::Whole)).collect();
            let wanted = Path::parsed(&self.name)?;
            wanted.get(..glob.len()).filter(|under| *under == glob.as_slice()).map(|_under| named)
        })
    }

    fn reaches<'item>(&self, item: &'item Item) -> Option<&'item Item> {
        match self.claimed {
            Claimed::Crates => Some(item).filter(|reached| reached.crated(Grain::Whole) == Item::krate(&self.name)),
            Claimed::Programs => item.kinded(Kind::Program)?.named(&self.name),
            Claimed::Protocols => {
                let spoken = item.kinded(Kind::Protocol).and_then(|protocol| protocol.named(&self.name));
                spoken.or_else(|| {
                    let wanted = Path::parsed(&self.name)?;
                    let (krate, within) = wanted.split_first().filter(|(_krate, within)| !within.is_empty())?;
                    let steps: Vec<&str> = item.steps().iter().map(Step::shown).collect();
                    let whole = item.crated(Grain::Whole);
                    whole.named(krate)?;
                    let reaching = steps.get(..within.len())?.iter().zip(within).all(|(step, name)| step == name);
                    reaching.then_some(item)
                })
            }
        }
    }
}

impl Overlap {
    fn segments(claim: &Claim) -> Vec<String> {
        let spelled = Item::krate(&claim.name).shown().to_owned();
        Path::parsed(&spelled).unwrap_or_else(|| vec![spelled])
    }

    fn of(own: &Claim, other: &Claim) -> Overlap {
        let kinds = own.claimed == other.claimed;
        let [mine, theirs] = [own, other].map(Overlap::segments);
        let shorter = mine.len().min(theirs.len());
        let shared = kinds && mine.get(..shorter) == theirs.get(..shorter);
        if shared { Overlap::Shared } else { Overlap::Apart }
    }
}
