use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::{mem, slice};

use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim as Stated, Claims, Item, Kin, Kind, Mark, Place, Relation};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Known;
use crate::lint::{Graph, Lint};
use crate::model::{Attribute, Constant, Expr, ExprKind, LiteralKind, Macro};
use crate::named::Named;
use crate::program::Program;
use crate::resolved::{Filing, Id, Resolved};
use crate::source::Source;
use crate::workspace::{Claim, Claimed, Package};

#[derive(Debug, Default)]
pub(crate) struct PortClaims {
    protocols: BTreeSet<Named>,
    programs: Gathered<Valued>,
    constants: BTreeMap<Named, Named>,
}

#[derive(Clone, Debug)]
enum Valued {
    Text(Named),
    Constant(Named),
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
struct Claiming<'held> {
    krate: Item,
    package: &'held Package,
    claim: &'held Claim,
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

    fn named(self, attribute: Attribute<'_>) -> Option<Valued> {
        let known = attribute.known().filter(|known| *known == self.attribute);
        known.and_then(|_known| attribute.assigned(self.key, Valued::of))
    }
}

impl Valued {
    fn of(value: Expr<'_>) -> Option<Valued> {
        match value.kind() {
            ExprKind::Lit(literal) => match literal.kind() {
                LiteralKind::Text(text) => Some(Valued::Text(Named::from(text.value.as_str()))),
                LiteralKind::Integer(_) | LiteralKind::Flag | LiteralKind::Other => None,
            },
            ExprKind::Path(path) => path.names().next_back().map(|last| Valued::Constant(last.text())),
            _ => None,
        }
    }

    fn text(&self, constants: &BTreeMap<Named, Named>) -> Option<Named> {
        match self {
            Valued::Text(text) => Some(text.clone()),
            Valued::Constant(name) => constants.get(name).cloned(),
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
        let text = match Valued::of(constant.value()) {
            Some(Valued::Text(text)) => Some(text),
            Some(Valued::Constant(_)) | None => None,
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
        let every = packages.iter().flat_map(|package| {
            let spoken = package.claims.iter().filter(|claim| claim.claimed == Claimed::Protocols);
            spoken.map(|claim| Claiming { krate: package.krate.clone(), package, claim })
        });
        let claiming: Vec<Claiming<'_>> = every.collect();
        let heard = program.bodies.heard().flat_map(|speech| {
            let own = &speech.filing.krate;
            let others: Vec<&Claiming<'_>> = claiming.iter().filter(|held| held.krate != *own).collect();
            let foreign = speech.claims.iter().filter(|claim| claim.object.kin(own) == Kin::Foreign);
            foreign.flat_map(move |uttered| {
                let met = others
                    .clone()
                    .into_iter()
                    .filter(|held| held.claim.meets(&uttered.subject, &uttered.object) == Overlap::Shared);
                met.map(|held| {
                    let said = format_args!("names {}, which {} claims", held.claim.name, held.package.name);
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
            let kin = reached.kin(&graph.filing(row.file).krate);
            kin == Kin::Foreign || matches!(reached.kind(), Kind::Program | Kind::Protocol)
        });
        let used = outward.map(|row| {
            let Filing { krate, place, .. } = graph.filing(row.file);
            BTreeMap::from([(krate, BTreeMap::from([(row.object, vec![Use { namer: row.subject, place: *place }])]))])
        });
        Seen { graph, used: Measure::total(used) }
    }

    fn naming(&self, package: &Package, claim: &Claim) -> impl Iterator<Item = Place> {
        let used = self.used.get(&package.krate).into_iter().flatten();
        used.flat_map(|(named, uses)| {
            let reached = self.graph.item(*named);
            let met = uses.iter().filter(|held| claim.meets(self.graph.item(held.namer), reached) == Overlap::Shared);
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
    fn meets(&self, subject: &Item, named: &Item) -> Overlap {
        let glob = subject.mark() == Some(Mark::UsedWhole);
        let along = || match named.along(&self.path) {
            Some(Ordering::Less) => glob,
            Some(Ordering::Equal | Ordering::Greater) => true,
            None => false,
        };
        let met = match (self.claimed, named.kind(), self.path.as_slice()) {
            (Claimed::Programs, Kind::Program, _) | (Claimed::Protocols, Kind::Protocol, _) => {
                named.shown() == self.name
            }
            (Claimed::Crates, _, _) | (Claimed::Protocols, _, [_, _, ..]) => along(),
            (Claimed::Programs, _, _) | (Claimed::Protocols, _, [] | [_]) => false,
        };
        if met { Overlap::Shared } else { Overlap::Apart }
    }
}

impl Overlap {
    fn of(own: &Claim, other: &Claim) -> Overlap {
        let kinds = own.claimed == other.claimed;
        let [mine, theirs] = [own, other].map(|claim| &claim.path);
        let shorter = mine.len().min(theirs.len());
        let shared = kinds && mine.get(..shorter) == theirs.get(..shorter);
        if shared { Overlap::Shared } else { Overlap::Apart }
    }
}
