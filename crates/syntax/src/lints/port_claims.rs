use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::{mem, slice};

use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim as Stated, Claims, Item, Kind, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Graph, Lint, Reads};
use crate::model::{Attribute, Constant, Expr, ExprKind, LiteralKind, Macro, Name, Path, Use};
use crate::resolved::Resolved;
use crate::source::{Place, Source};
use crate::workspace::{Claim, Claimed, Package};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Used {
    Spelled(Vec<String>),
    Program(String),
    Protocol(String),
}

impl Used {
    fn item(&self, krate: &str) -> Item {
        match self {
            Used::Spelled(segments) => Item::of(Kind::Term, krate, segments),
            Used::Program(name) => Item::of(Kind::Program, krate, slice::from_ref(name)),
            Used::Protocol(name) => Item::of(Kind::Protocol, krate, slice::from_ref(name)),
        }
    }

    fn of(item: &Item) -> Used {
        let spelled: Vec<String> = item.steps().iter().map(|step| step.shown().to_owned()).collect();
        match item.kind() {
            Kind::Program => Used::Program(item.shown().to_owned()),
            Kind::Protocol => Used::Protocol(item.shown().to_owned()),
            Kind::File
            | Kind::Crate
            | Kind::Module
            | Kind::Type
            | Kind::Trait
            | Kind::Macro
            | Kind::Term
            | Kind::Local
            | Kind::Shape
            | Kind::Meta => Used::Spelled(spelled),
        }
    }
}

#[derive(Debug)]
pub(crate) struct PortClaims {
    used: BTreeSet<Used>,
    spelled: Gathered<Vec<String>>,
    imported: BTreeMap<String, Vec<String>>,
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
    attribute: &'static str,
    key: &'static str,
}

impl Marker {
    const PROGRAM: Marker = Marker { attribute: "request", key: "program" };
    const PROTOCOL: Marker = Marker { attribute: "protocol", key: "name" };

    fn named(self, attribute: Attribute<'_>) -> Option<Named> {
        attribute.path().single().filter(|marked| *marked == self.attribute)?;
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
    const OWN: &'static str = "self";
    const FIX: &'static str = "name what the port claims in its shipped code, or drop the claim";
    const SOLE: &'static str = "keep each foreign interface in one port crate, and have the others use that port";

    fn resolved(&self, spelled: &[String]) -> Vec<String> {
        let (first, rest) = spelled.split_first().map_or((None, spelled), |(head, tail)| (Some(head), tail));
        let expanded = first.and_then(|head| self.imported.get(head)).cloned();
        expanded.map_or_else(|| spelled.to_vec(), |full| full.into_iter().chain(rest.iter().cloned()).collect())
    }

    fn valued(&mut self, name: String, value: Expr<'_>) {
        let text = match Named::of(value) {
            Some(Named::Text(text)) => Some(text),
            Some(Named::Constant(_)) | None => None,
        };
        let earlier = mem::take(&mut self.constants);
        self.constants = earlier.into_iter().chain(text.map(|found| (name, found))).collect();
    }

    fn unverified<'claim>(claim: &'claim Claim, used: &BTreeSet<Used>) -> Option<&'claim Claim> {
        let name = claim.name();
        let found = match claim.claimed() {
            Claimed::Crates => {
                let spelled: String = name.chars().map(|letter| if letter == '-' { '_' } else { letter }).collect();
                used.iter().find(|seen| matches!(seen, Used::Spelled(segments) if segments.first() == Some(&spelled)))
            }
            Claimed::Programs => used.get(&Used::Program(name.to_owned())),
            Claimed::Protocols => {
                let wanted: Vec<String> = Path::parsed(name).unwrap_or_default();
                let spelled = |seen: &&Used| matches!(seen, Used::Spelled(segments) if wanted.get(1).is_some() && segments.get(..wanted.len()) == Some(wanted.as_slice()));
                used.get(&Used::Protocol(name.to_owned())).or_else(|| used.iter().find(spelled))
            }
        };
        match found {
            Some(_seen) => None,
            None => Some(claim),
        }
    }
}

impl Hooks for PortClaims {
    fn import(&mut self, item: Use<'_>) -> Descent {
        let bindings: Vec<(String, Vec<String>)> = item
            .leaves()
            .iter()
            .filter_map(|leaf| {
                let path: Vec<String> = leaf.path().iter().map(|name| name.text()).collect();
                let end = leaf.end();
                let original = end.original?.text();
                let full =
                    if original == PortClaims::OWN { path } else { path.into_iter().chain([original]).collect() };
                let bound = end.bound.map(Name::text).filter(|name| name != PortClaims::OWN);
                Some((bound.or_else(|| full.last().cloned())?, full))
            })
            .collect();
        self.used.joining(bindings.iter().map(|(_bound, full)| Used::Spelled(full.clone())).collect());
        let earlier = mem::take(&mut self.imported);
        self.imported = earlier.into_iter().chain(bindings).collect();
        Descent::Over
    }

    fn path(&mut self, path: Path<'_>) -> Descent {
        self.spelled.gathering(vec![path.spelled()]);
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        self.programs.gathering(Vec::from_iter(Marker::PROGRAM.named(attribute)));
        let protocol = Marker::PROTOCOL.named(attribute).and_then(|named| named.text(&BTreeMap::new()));
        self.used.joining(BTreeSet::from_iter(protocol.map(Used::Protocol)));
        Descent::Into
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        self.valued(constant.name().text(), constant.value());
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for PortClaims {
    const HEADLINE: &'static str =
        "a port names every crate, program, std item and protocol it claims to own, and no other crate holds it";

    type Fact = Findings;

    fn new(_: &'file Source) -> PortClaims {
        PortClaims {
            used: BTreeSet::new(),
            spelled: Gathered::default(),
            imported: BTreeMap::new(),
            programs: Gathered::default(),
            constants: BTreeMap::new(),
        }
    }

    fn fact(self, _source: &'file Source) -> Findings {
        Findings::default()
    }
}

impl<'file> Graph<'file> for PortClaims {
    const READS: Reads = Reads::Names;

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let resolved: Vec<Used> = self.spelled.iter().map(|spelled| Used::Spelled(self.resolved(spelled))).collect();
        let programs: Vec<Used> =
            self.programs.iter().filter_map(|named| named.text(&self.constants)).map(Used::Program).collect();
        let used: BTreeSet<Used> = match source.place() {
            Place::Shipped => self.used.iter().cloned().chain(resolved).chain(programs).collect(),
            Place::Tests | Place::Elsewhere => BTreeSet::new(),
        };
        let whole = Item::of(Kind::Crate, &krate, &[]);
        let held = used
            .into_iter()
            .map(|seen| Stated::new(whole.clone(), Relation::Names(Anchor::Rooted), seen.item(&krate), 0));
        Claims::of(held)
    }

    fn judged(held: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        PortClaims::judging(&Seen::of(held), packages)
    }
}

#[derive(Debug, Default)]
struct Seen(BTreeMap<String, BTreeSet<Used>>);

impl Seen {
    fn of(held: &Resolved) -> Seen {
        let stated = held.stated(Relation::Names(Anchor::Rooted));
        let named = stated.filter(|row| held.item(row.subject).kinded(Kind::Crate).is_some()).map(|row| {
            let krate = held.item(row.subject).shown().to_owned();
            BTreeMap::from([(krate, BTreeSet::from([Used::of(held.item(row.object))]))])
        });
        Seen(Measure::total(named))
    }

    fn holders(&self, claim: &Claim, packages: &[Arc<Package>]) -> Vec<String> {
        let unused = BTreeSet::new();
        let named = |package: &Arc<Package>| match claim.claimed() {
            Claimed::Crates => false,
            Claimed::Programs | Claimed::Protocols => {
                let seen = self.0.get(&package.crate_name()).unwrap_or(&unused);
                PortClaims::unverified(claim, seen).is_none()
            }
        };
        let holding = |package: &&Arc<Package>| {
            package.claims().iter().any(|own| Overlap::of(own, claim) == Overlap::Shared) || named(package)
        };
        packages.iter().filter(holding).map(|package| package.name().to_owned()).collect()
    }
}

impl PortClaims {
    fn judging(seen: &Seen, packages: &[Arc<Package>]) -> Vec<Finding> {
        let unused = BTreeSet::new();
        packages
            .iter()
            .flat_map(|package| {
                let named = seen.0.get(&package.crate_name()).unwrap_or(&unused);
                let unverified =
                    package.claims().iter().filter_map(|claim| PortClaims::unverified(claim, named)).map(|claim| {
                        let kind: &str = claim.claimed().into();
                        let said = format_args!("claims {kind} {} but never names it", claim.name());
                        Found::at(claim.line(), said, PortClaims::FIX)
                    });
                let shared = package.claims().iter().filter_map(|claim| {
                    let holders = seen.holders(claim, packages);
                    let kind: &str = claim.claimed().into();
                    let listed = holders.join(", ");
                    let said = format_args!("{kind} {} is held by {listed}", claim.name());
                    holders.get(1).map(|_second| Found::at(claim.line(), said, PortClaims::SOLE))
                });
                unverified.chain(shared).map(|each| each.in_file(PortClaims::HEADLINE, package.manifest()))
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overlap {
    Shared,
    Apart,
}

impl Overlap {
    fn segments(claim: &Claim) -> Vec<String> {
        let spelled: String = claim.name().chars().map(|letter| if letter == '-' { '_' } else { letter }).collect();
        Path::parsed(&spelled).unwrap_or_else(|| vec![spelled.clone()])
    }

    fn of(own: &Claim, other: &Claim) -> Overlap {
        let kinds = own.claimed() == other.claimed();
        let [mine, theirs] = [own, other].map(Overlap::segments);
        let shorter = mine.len().min(theirs.len());
        let shared = kinds && mine.get(..shorter) == theirs.get(..shorter);
        if shared { Overlap::Shared } else { Overlap::Apart }
    }
}
