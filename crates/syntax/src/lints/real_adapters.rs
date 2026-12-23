use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{Gathered, Measure};
use variant_ports::Enumerated;

use crate::claims::{Anchor, Claim, Claims, Grain, Item as Named, Kind, Mark as Marking, Place, Relation, Trim};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Known;
use crate::lint::{Graph, Lint};
use crate::model::{Impl, Macro, Module, Name, Struct, Trait};
use crate::resolved::{Id, Resolved, Row};
use crate::source::{Opened, Source};
use crate::workspace::{Charter, Package};

#[derive(Debug)]
pub(crate) struct RealAdapters<'file> {
    source: &'file Source,
    opened: Opened<'file>,
    admitted: Admitted,
    claims: Gathered<Claim>,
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

    fn of(resolved: &Resolved) -> BTreeMap<Id, Admitted> {
        let held = resolved.stated(Relation::Holds);
        let marks = held.filter(|row| resolved.item(row.subject).kinded(Kind::File).is_some());
        let every = [Admitted::Everything, Admitted::Own, Admitted::Nothing];
        let read = marks.filter_map(|row| {
            let object = resolved.item(row.object);
            let admits = every.into_iter().find(|admits| object.holds(admits.mark()).is_some())?;
            Some(BTreeMap::from([(row.file, Some(admits))]))
        });
        let last: BTreeMap<Id, Option<Admitted>> = Measure::total(read);
        last.into_iter().filter_map(|(file, admits)| Some((file, admits?))).collect()
    }

    fn contract(self, own: &Named, built: &BTreeSet<Named>, krate: &Named) -> Option<Named> {
        match self {
            Admitted::Own => built.contains(krate).then(|| own.clone()),
            Admitted::Everything | Admitted::Nothing => None,
        }
    }

    fn wired(resolved: &Resolved, admitted: &BTreeMap<Id, Admitted>) -> BTreeSet<Named> {
        let roots = admitted.iter().filter(|(_file, admits)| **admits == Admitted::Everything);
        roots.map(|(file, _admits)| resolved.filing(*file).krate.crated(Grain::Whole)).collect()
    }

    fn reaching(self, own: &Named, programs: &BTreeSet<Named>) -> Allowed {
        match self {
            Admitted::Everything => Allowed::Admitted,
            Admitted::Own if programs.contains(own) => Allowed::Admitted,
            Admitted::Own | Admitted::Nothing => Allowed::Shunned,
        }
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Sighting {
    file: Id,
    line: Line,
    reached: Named,
}

#[derive(Debug)]
struct Reaching {
    admits: Admitted,
    krate: Named,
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

    fn marking(self) -> Marking {
        match self {
            Mark::Real => Marking::RealAdapter,
            Mark::Ask => Marking::Port,
        }
    }
}

impl RealAdapters<'_> {
    const SERVE: &'static str = "Serve";
    const FIX: &'static str = "build over a double here, and wire the real adapter in a program's root: a binary's main.rs or a proc macro's lib.rs";
    const DOUBLED: &'static str = "record the input and feed it through the production pipeline";

    fn doubled(&self, item: Impl<'_>) -> Option<Claim> {
        Some(self.source.place()).filter(|place| *place == Place::Tests)?;
        let implemented = item.implemented()?;
        let served = implemented.last().filter(|last| last.name() == RealAdapters::SERVE);
        let trait_path = served.and_then(|serve| serve.types().next()?.path()).unwrap_or(implemented);
        let last = trait_path.names().next_back()?;
        let written = self.opened.spelling(trait_path.rooting(), &trait_path.spelled())?;
        let filled = self.source.item(Kind::Term, &written.names);
        Some(self.source.states(Relation::Fills(Anchor::Written(written.writing)), filled, last.line()))
    }

    fn marks(&self, name: Name<'_>, mark: Marking) -> Claim {
        let held = self.source.item(Kind::Crate, &[]).marking(mark);
        Claim::new(self.source.item(Kind::Term, &[name.text()]), Relation::Holds, held, Line::default())
    }

    fn marked(item: Impl<'_>, mark: Mark) -> Option<Name<'_>> {
        item.implemented()?.names().next_back().filter(|implemented| *implemented == mark.text())?;
        item.ty().path()?.names().next_back()
    }

    fn ported(&self) -> Option<Charter> {
        Some(self.source.charter()).filter(|held| *held == Charter::Port && self.source.place() == Place::Shipped)
    }
}

impl Hooks for RealAdapters<'_> {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Impl, Node::Struct, Node::Trait, Node::Macro]);

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.opened.entered(module);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.opened.left();
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let ported = self.ported().into_iter().flat_map(|_port| Mark::VARIANTS);
        let named = ported.filter_map(|mark| Some(self.marks(RealAdapters::marked(item, *mark)?, mark.marking())));
        self.claims.gathering(named.chain(self.doubled(item)).collect());
        Descent::Into
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let derived = item.attributes().derives(Known::Derive);
        let ported = self.ported().into_iter().flat_map(|_port| Mark::VARIANTS);
        let worn = ported.filter(|mark| derived.iter().any(|derive| *derive == mark.text()));
        self.claims.gathering(worn.map(|mark| self.marks(item.name(), mark.marking())).collect());
        Descent::Into
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let port = self.ported().map(|_port| self.marks(item.name(), Marking::Port));
        self.claims.gathering(Vec::from_iter(port));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for RealAdapters<'file> {
    const HEADLINE: &'static str = "a port's real adapter is named only in a program's root and the tests that run that program, its own port crate's tests, and the contract tests of a real adapter built over it, and a test implements a port's trait only in the last two";

    fn new(source: &'file Source) -> RealAdapters<'file> {
        let admitted = match (source.program_root(), source.place()) {
            (Some(_main), _) => Admitted::Everything,
            (None, Place::Tests) => Admitted::Own,
            (None, Place::Shipped | Place::Elsewhere) => Admitted::Nothing,
        };
        RealAdapters { source, opened: source.opened(), admitted, claims: Gathered::default() }
    }
}

impl<'file> Graph<'file> for RealAdapters<'file> {
    fn claimed(&self, source: &'file Source) -> Claims {
        let admits = source.item(Kind::Crate, &[]).marking(self.admitted.mark());
        let marked = source.states(Relation::Holds, admits, Line::default());
        Claims::of(self.claims.iter().cloned().chain([marked]).chain(source.builds()))
    }

    fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        RealAdapters::judging(graph)
    }
}

impl RealAdapters<'_> {
    fn held(resolved: &Resolved, mark: Marking) -> BTreeSet<Named> {
        let held = resolved.stated(Relation::Holds);
        let marked = held
            .filter(|row| resolved.item(row.object).holds(mark).is_some())
            .filter_map(|row| resolved.item(row.subject).kinded(Kind::Term));
        marked.map(|item| item.trimmed(Trim::Exported)).collect()
    }

    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let real = RealAdapters::held(resolved, Marking::RealAdapter);
        let ports = RealAdapters::held(resolved, Marking::Port);
        let holders: BTreeSet<Named> = real.iter().map(|item| item.crated(Grain::Whole)).collect();
        let admitted = Admitted::of(resolved);
        let builds = resolved.stated(Relation::Builds).map(|row| {
            let whole = resolved.item(row.object).crated(Grain::Whole);
            BTreeMap::from([(row.file, BTreeSet::from([whole]))])
        });
        let built: BTreeMap<Id, BTreeSet<Named>> = Measure::total(builds);
        let programs = Admitted::wired(resolved, &admitted);
        let unbuilt = BTreeSet::new();
        let open = |row: &Row| {
            let admits = admitted.get(&row.file).copied().unwrap_or(Admitted::Nothing);
            let own = resolved.item(row.subject).crated(Grain::Whole);
            let krate = resolved.item(row.object).crated(Grain::Whole);
            let here = built.get(&row.file).unwrap_or(&unbuilt);
            match Contract::of(admits.contract(&own, here, &krate), &holders) {
                Contract::Open => Some(Reaching { admits, krate }),
                Contract::Held => None,
            }
        };
        let naming = resolved.stated(Relation::Names(Anchor::Known));
        let placed = naming.filter(|row| resolved.item(row.subject).placed().is_some());
        let elsewhere = placed.filter(|row| resolved.item(row.subject).sibling(resolved.item(row.object)).is_none());
        let sighted = elsewhere.filter_map(|row| {
            let own = resolved.item(row.subject).crated(Grain::Whole);
            let reaching = open(row).filter(|at| at.admits.reaching(&own, &programs) == Allowed::Shunned);
            let adapter = reaching.filter(|_shunned| real.contains(&resolved.item(row.object).trimmed(Trim::Exported)));
            adapter.map(|at| {
                let reached = resolved.item(row.object).trimmed(Trim::Exported);
                let said = format_args!("names {}::{}, a port's real adapter", at.krate.shown(), reached.shown());
                let found = row.line.found(said, RealAdapters::FIX);
                let sighting = Sighting { file: row.file, line: row.line, reached };
                (sighting, found.in_file(RealAdapters::HEADLINE, &resolved.filing(row.file).path))
            })
        });
        let once: BTreeMap<Sighting, Finding> = sighted.collect();
        let named = once.into_values();
        let filling = resolved.stated(Relation::Fills(Anchor::Known));
        let outside = filling.filter(|row| resolved.item(row.subject).sibling(resolved.item(row.object)).is_none());
        let filled = outside.filter_map(|row| {
            let doubled = open(row).filter(|_open| ports.contains(&resolved.item(row.object).trimmed(Trim::Exported)));
            doubled.map(|at| {
                let said = format_args!(
                    "a test fills {}::{}, a port's trait or op, outside its crate",
                    at.krate.shown(),
                    resolved.item(row.object).shown()
                );
                let found = row.line.found(said, RealAdapters::DOUBLED);
                found.in_file(RealAdapters::HEADLINE, &resolved.filing(row.file).path)
            })
        });
        named.chain(filled).collect()
    }
}
