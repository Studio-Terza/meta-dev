use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::{mem, slice};

use newtype::Wrapping;
use pipeline::Gathered;
use variant_ports::Enumerated;

use crate::claims::{Anchor, Claim, Claimed, Claims, Filed, Grain, Item as Named, Kind, Mark as Marking, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::Lint;
use crate::model::{Impl, Macro, Name, Struct, Trait, Use};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum AdapterFact {
    Real { crate_name: String, name: String },
    Named { crate_name: String, name: String, line: usize },
    Port { crate_name: String, name: String },
    Doubled { crate_name: String, name: String, line: usize },
}

#[derive(Debug)]
pub(crate) struct RealAdapters<'file> {
    source: &'file Source,
    admitted: Admitted,
    imported: BTreeMap<String, Imported>,
    facts: Gathered<AdapterFact>,
}

#[derive(Clone, Debug)]
struct Imported {
    crate_name: String,
    name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admitted {
    Everything,
    Own,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Allowed {
    Admitted,
    Shunned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Contract {
    Held,
    Open,
}

impl Admitted {
    fn mark(self) -> Marking {
        match self {
            Admitted::Everything => Marking::AdmitsEverything,
            Admitted::Own => Marking::AdmitsOwn,
            Admitted::Nothing => Marking::AdmitsNothing,
        }
    }

    fn of(filed: &Filed<'_>) -> Admitted {
        let held = filed.claims.stated(Relation::Holds);
        let marks = held.filter(|claim| claim.subject.kinded(Kind::File).is_some());
        let every = [Admitted::Everything, Admitted::Own, Admitted::Nothing];
        let read =
            marks.filter_map(|claim| every.into_iter().find(|admits| claim.object.holds(admits.mark()).is_some()));
        read.last().unwrap_or(Admitted::Nothing)
    }

    fn reading(self, own: &Named, krate: &Named) -> Allowed {
        match self {
            Admitted::Everything => Allowed::Admitted,
            Admitted::Own if own == krate => Allowed::Admitted,
            Admitted::Own | Admitted::Nothing => Allowed::Shunned,
        }
    }

    fn contract(self, own: &Named, built: &BTreeSet<Named>, krate: &Named) -> Option<Named> {
        match self {
            Admitted::Own => built.contains(krate).then(|| own.clone()),
            Admitted::Everything | Admitted::Nothing => None,
        }
    }
}

impl Contract {
    fn of(contract: Option<Named>, holders: &BTreeSet<Named>) -> Contract {
        let held = contract.filter(|own| holders.contains(own));
        match held {
            Some(_held) => Contract::Held,
            None => Contract::Open,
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
    const FIX: &'static str = "build over a double here, and wire the real adapter in a program's root: a binary's main.rs or a proc macro's lib.rs";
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
            crate_name: written.crate_name,
            name: written.name,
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

    fn named(first: Option<Name<'_>>, name: Name<'_>) -> Option<AdapterFact> {
        let crate_name = first?.text();
        Some(AdapterFact::Named { crate_name, name: name.text(), line: name.line() })
    }
}

impl Hooks for RealAdapters<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let doubled = self.doubled(item);
        let marked = self
            .ported()
            .filter_map(|mark| RealAdapters::marked(item, mark).map(|name| mark.fact(crate_name.clone(), name.text())));
        self.facts.gathering(marked.chain(doubled).collect());
        Descent::Into
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let derived = item.attributes().derives(RealAdapters::DERIVE);
        let marked = self
            .ported()
            .filter(|mark| derived.iter().any(|derive| *derive == mark.text()))
            .map(|mark| mark.fact(crate_name.clone(), item.name().text()));
        self.facts.gathering(marked.collect());
        Descent::Into
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let crate_name = self.source.package().crate_name();
        let port = self.source.ported().map(|_ported| AdapterFact::Port { crate_name, name: item.name().text() });
        self.facts.gathering(Vec::from_iter(port));
        Descent::Into
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let leaves = item.leaves();
        let named: Vec<AdapterFact> = leaves
            .iter()
            .filter_map(|leaf| {
                leaf.end().original.and_then(|name| RealAdapters::named(leaf.path().first().copied(), name))
            })
            .collect();
        self.facts.gathering(named);
        let imported = leaves.iter().filter_map(|leaf| {
            let crate_name = leaf.path().first()?.text();
            let name = leaf.end().original?.text();
            Some((leaf.end().bound?.text(), Imported { crate_name, name }))
        });
        let earlier = mem::take(&mut self.imported);
        self.imported = earlier.into_iter().chain(imported).collect();
        Descent::Over
    }

    fn path(&mut self, path: crate::model::Path<'_>) -> Descent {
        let named = path.names().nth(1).and_then(|second| RealAdapters::named(path.names().next(), second));
        self.facts.gathering(Vec::from_iter(named));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for RealAdapters<'file> {
    const HEADLINE: &'static str = "a port's real adapter is named, and its traits implemented in tests, only in a program's root, its own port crate's tests, and the contract tests of a real adapter built over it";

    type Fact = Findings;

    fn new(source: &'file Source) -> RealAdapters<'file> {
        let admitted = match (source.program_root(), source.place()) {
            (Some(_main), _) => Admitted::Everything,
            (None, Place::Tests) => Admitted::Own,
            (None, Place::Shipped | Place::Elsewhere) => Admitted::Nothing,
        };
        RealAdapters { source, admitted, imported: BTreeMap::new(), facts: Gathered::default() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let file = Named::file(&krate, source.shown());
        let own = Named::of(Kind::Crate, &krate, &[]);
        let admits = Named::marked(&krate, self.admitted.mark());
        let marked = Claim::new(file.clone(), Relation::Holds, admits, 0);
        let built = source
            .package()
            .built_over()
            .map(|over| Claim::new(own.clone(), Relation::Builds, Named::of(Kind::Crate, &over, &[]), 0));
        let held = self.facts.iter().map(|fact| match fact {
            AdapterFact::Real { crate_name, name } => RealAdapters::marks(crate_name, name, Marking::RealAdapter),
            AdapterFact::Port { crate_name, name } => RealAdapters::marks(crate_name, name, Marking::Port),
            AdapterFact::Named { crate_name, name, line } => {
                let reached = Named::of(Kind::Term, crate_name, slice::from_ref(name));
                Claim::new(file.clone(), Relation::Names(Anchor::Rooted), reached, *line)
            }
            AdapterFact::Doubled { crate_name, name, line } => {
                let filled = Named::of(Kind::Term, crate_name, slice::from_ref(name));
                Claim::new(file.clone(), Relation::Fills, filled, *line)
            }
        });
        Claims::of(held.chain([marked]).chain(built))
    }

    fn judged(claimed: &Claimed, _: &[Arc<Package>]) -> Vec<Finding> {
        RealAdapters::judging(claimed)
    }
}

impl RealAdapters<'_> {
    fn marks(crate_name: &str, name: &str, mark: Marking) -> Claim {
        let marked = Named::of(Kind::Term, crate_name, slice::from_ref(&name.to_owned()));
        Claim::new(marked, Relation::Holds, Named::marked(crate_name, mark), 0)
    }

    fn held(claimed: &Claimed, mark: Marking) -> BTreeSet<&Named> {
        let marked = claimed.files().flat_map(|filed| {
            let held = filed.claims.stated(Relation::Holds);
            held.filter(|claim| claim.object.holds(mark).is_some())
                .filter_map(|claim| claim.subject.kinded(Kind::Term))
                .collect::<Vec<&Named>>()
        });
        marked.collect()
    }

    fn judging(claimed: &Claimed) -> Vec<Finding> {
        let real = RealAdapters::held(claimed, Marking::RealAdapter);
        let ports = RealAdapters::held(claimed, Marking::Port);
        let holders: BTreeSet<Named> = real.iter().map(|item| item.crated(Grain::Whole)).collect();
        let found = claimed.files().flat_map(|filed| {
            let shown = filed.shown();
            let admitted = Admitted::of(&filed);
            let built: BTreeSet<Named> =
                filed.claims.stated(Relation::Builds).map(|claim| claim.object.crated(Grain::Whole)).collect();
            let open = |claim: &Claim| {
                let own = claim.subject.crated(Grain::Whole);
                let krate = claim.object.crated(Grain::Whole);
                match Contract::of(admitted.contract(&own, &built, &krate), &holders) {
                    Contract::Open => Some((own, krate)),
                    Contract::Held => None,
                }
            };
            let naming = filed.claims.stated(Relation::Names(Anchor::Rooted));
            let named = naming.filter(|claim| claim.subject.kinded(Kind::File).is_some()).filter_map(|claim| {
                let shunned = open(claim).filter(|(own, krate)| admitted.reading(own, krate) == Allowed::Shunned);
                let adapter = shunned.filter(|_shunned| real.contains(&claim.object));
                adapter.map(|(_own, krate)| {
                    let said = format_args!("names {}::{}, a port's real adapter", krate.shown(), claim.object.shown());
                    Found::at(*claim.line.inner(), said, RealAdapters::FIX).in_file(RealAdapters::HEADLINE, &shown)
                })
            });
            let filling = filed.claims.stated(Relation::Fills);
            let filled = filling.filter_map(|claim| {
                let doubled = open(claim).filter(|_open| ports.contains(&claim.object));
                doubled.map(|(_own, krate)| {
                    let said = format_args!(
                        "a test fills {}::{}, a port's trait or op, outside its crate",
                        krate.shown(),
                        claim.object.shown()
                    );
                    Found::at(*claim.line.inner(), said, RealAdapters::DOUBLED).in_file(RealAdapters::HEADLINE, &shown)
                })
            });
            named.chain(filled).collect::<Vec<Finding>>()
        });
        found.collect()
    }
}
