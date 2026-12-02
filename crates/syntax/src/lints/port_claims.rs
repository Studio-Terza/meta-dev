use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use invariants::Ignoring;
use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, ExprLit, ImplItemConst, ItemConst, ItemUse, Lit, Macro, Meta, Path, Token};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Fact, Lint, Reads};
use crate::source::{Place, Source};
use crate::use_leaf::UseLeaf;
use crate::workspace::{Claim, Claimed, Package};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Used {
    Spelled(Vec<String>),
    Program(String),
    Protocol(String),
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct ClaimFacts(BTreeMap<String, BTreeSet<Used>>);
}

#[derive(Debug)]
pub(crate) struct PortClaims {
    used: BTreeSet<Used>,
    spelled: Vec<Vec<String>>,
    imported: BTreeMap<String, Vec<String>>,
    programs: Vec<Named>,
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

    fn named(self, attribute: &Attribute) -> Option<Named> {
        Some(attribute).filter(|marked| marked.path().is_ident(self.attribute))?;
        let metas = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        metas.ignoring(Ignored::Unparsed)?.into_iter().find_map(|meta| match meta {
            Meta::NameValue(pair) if pair.path.is_ident(self.key) => Named::of(&pair.value),
            Meta::NameValue(_) | Meta::Path(_) | Meta::List(_) => None,
        })
    }
}

impl Named {
    fn of(value: &Expr) -> Option<Named> {
        match value {
            Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Some(Named::Text(text.value())),
            Expr::Path(path) => path.path.segments.last().map(|last| Named::Constant(last.ident.to_string())),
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

    fn constant(&mut self, name: String, value: &Expr) {
        let text = match Named::of(value) {
            Some(Named::Text(text)) => Some(text),
            Some(Named::Constant(_)) | None => None,
        };
        self.constants.extend(text.map(|found| (name, found)));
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
                let item = syn::parse_str::<Path>(name).ignoring(Ignored::Unparsed);
                let wanted: Vec<String> =
                    item.map_or_default(|path| path.segments.iter().map(|segment| segment.ident.to_string()).collect());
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

#[derive::hooked]
impl Hooks for PortClaims {
    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let leaves = UseLeaf::of_tree(&item.tree);
        let bindings: Vec<(String, Vec<String>)> = leaves
            .iter()
            .filter_map(|leaf| {
                let path: Vec<String> = leaf.path().iter().map(ToString::to_string).collect();
                let end = leaf.end();
                let original = end.original?.to_string();
                let full =
                    if original == PortClaims::OWN { path } else { path.into_iter().chain([original]).collect() };
                let bound = end.bound.map(ToString::to_string).filter(|name| name != PortClaims::OWN);
                Some((bound.or_else(|| full.last().cloned())?, full))
            })
            .collect();
        self.used.extend(bindings.iter().map(|(_bound, full)| Used::Spelled(full.clone())));
        self.imported.extend(bindings);
        Descent::Over
    }

    fn path(&mut self, path: &Path) -> Descent {
        self.spelled.push(path.segments.iter().map(|segment| segment.ident.to_string()).collect());
        Descent::Into
    }

    fn attribute(&mut self, attribute: &Attribute) -> Descent {
        self.programs.extend(Marker::PROGRAM.named(attribute));
        let protocol = Marker::PROTOCOL.named(attribute).and_then(|named| named.text(&BTreeMap::new()));
        self.used.extend(protocol.map(Used::Protocol));
        Descent::Into
    }

    fn item_const(&mut self, item: &ItemConst) -> Descent {
        self.constant(item.ident.to_string(), &item.expr);
        Descent::Into
    }

    fn impl_item_const(&mut self, item: &ImplItemConst) -> Descent {
        self.constant(item.ident.to_string(), &item.expr);
        Descent::Into
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for PortClaims {
    const HEADLINE: &'static str =
        "a port names every crate, program, std item and protocol it claims to own, and no other crate holds it";
    const READS: Reads = Reads::Shipped;

    type Fact = ClaimFacts;

    fn new(_: &'file Source) -> PortClaims {
        PortClaims {
            used: BTreeSet::new(),
            spelled: Vec::new(),
            imported: BTreeMap::new(),
            programs: Vec::new(),
            constants: BTreeMap::new(),
        }
    }

    fn fact(self, source: &'file Source) -> ClaimFacts {
        let resolved: Vec<Used> = self.spelled.iter().map(|spelled| Used::Spelled(self.resolved(spelled))).collect();
        let programs: Vec<Used> =
            self.programs.iter().filter_map(|named| named.text(&self.constants)).map(Used::Program).collect();
        let used = match source.place() {
            Place::Shipped => self.used.into_iter().chain(resolved).chain(programs).collect(),
            Place::Tests | Place::Elsewhere => BTreeSet::new(),
        };
        ClaimFacts(BTreeMap::from([(source.package().crate_name(), used)]))
    }
}

impl ClaimFacts {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overlap {
    Shared,
    Apart,
}

impl Overlap {
    fn segments(claim: &Claim) -> Vec<String> {
        let spelled: String = claim.name().chars().map(|letter| if letter == '-' { '_' } else { letter }).collect();
        let parsed = syn::parse_str::<Path>(&spelled).ignoring(Ignored::Unparsed);
        let named = |path: Path| path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        parsed.map_or_else(|| vec![spelled.clone()], named)
    }

    fn of(own: &Claim, other: &Claim) -> Overlap {
        let kinds = own.claimed() == other.claimed();
        let [mine, theirs] = [own, other].map(Overlap::segments);
        let shorter = mine.len().min(theirs.len());
        let shared = kinds && mine.get(..shorter) == theirs.get(..shorter);
        if shared { Overlap::Shared } else { Overlap::Apart }
    }
}

impl Fact for ClaimFacts {
    fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding> {
        let unused = BTreeSet::new();
        packages
            .iter()
            .flat_map(|package| {
                let seen = self.0.get(&package.crate_name()).unwrap_or(&unused);
                let unverified =
                    package.claims().iter().filter_map(|claim| PortClaims::unverified(claim, seen)).map(|claim| {
                        let kind: &str = claim.claimed().into();
                        let said = format_args!("claims {kind} {} but never names it", claim.name());
                        Found::at(claim.line(), said, PortClaims::FIX)
                    });
                let shared = package.claims().iter().filter_map(|claim| {
                    let holders = self.holders(claim, packages);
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
