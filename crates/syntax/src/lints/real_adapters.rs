use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;

use crate::claims::{Anchor, Grain, Item, Kin, Kind, Mark, Relation, Trim};
use crate::finding::{Finding, Line};
use crate::heard::{Filing, Place, Start};
use crate::known::Known;
use crate::named::Named;
use crate::program::Program;
use crate::resolved::{Resolved, Row};
use crate::rule::Rule;
use crate::workspace::{Charter, Package};

#[derive(Debug)]
pub(crate) struct RealAdapters<'held> {
    real: BTreeSet<Item>,
    ports: BTreeSet<Item>,
    programs: BTreeSet<&'held Item>,
    built: BTreeMap<&'held Item, BTreeSet<Item>>,
}

#[derive(Clone, Copy, Debug)]
struct Sighting<'held> {
    filing: &'held Filing,
    reached: &'held Item,
    line: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Contract {
    Held,
    Open,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Wired {
    #[strum(
        to_string = "names {krate}::{named}, a port's real adapter",
        message = "build over a double here, and wire the real adapter in a program's root: a binary's main.rs or a proc macro's lib.rs"
    )]
    Real { krate: Text, named: Text },
    #[strum(
        to_string = "a test fills {krate}::{named}, a port's trait or op, outside its crate",
        message = "record the input and feed it through the production pipeline"
    )]
    Double { krate: Text, named: Text },
}

impl<'held> Sighting<'held> {
    fn named(program: &'held Program) -> impl Iterator<Item = Sighting<'held>> {
        let graph = &program.graph;
        let signed = graph.stated(Relation::Names(Anchor::Known)).map(|row| Sighting {
            filing: graph.filing(row.file),
            reached: graph.item(row.object),
            line: row.line,
        });
        let spoken = program.bodies.iter().flat_map(|speech| {
            let filing = &*speech.filing;
            speech.claims.iter().map(move |claim| Sighting { filing, reached: &claim.object, line: claim.line })
        });
        signed.chain(spoken)
    }

    fn filling(graph: &'held Resolved) -> impl Iterator<Item = Sighting<'held>> {
        let worn = graph.slots().iter().filter(|slot| {
            let node = graph.item(slot.above).kind() != Kind::Term;
            node && graph.item(slot.held).marks().last() == Some(&Mark::Coloured)
        });
        worn.filter_map(|slot| {
            let mut coloured = slot.named().map(|held| graph.item(held));
            let head = coloured.next()?;
            let served = match Named::from(head).known() {
                Some(Known::Serve) => coloured.next(),
                _own => None,
            };
            let filing = graph.filing(slot.file);
            let sighting = Sighting { filing, reached: served.unwrap_or(head), line: slot.line };
            (filing.place == Place::Tests).then_some(sighting)
        })
    }
}

impl<'held> RealAdapters<'held> {
    pub(crate) fn judged(program: &'held Program, packages: &'held [Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let porting = packages.iter().filter(|package| package.charter() == Charter::Port);
        let charted: BTreeSet<&Item> = porting.map(|package| &package.krate).collect();
        let ported = |row: &&Row| {
            let filing = graph.filing(row.file);
            filing.place == Place::Shipped && charted.contains(&filing.krate)
        };
        let wearing = |wanted: Known| {
            let worn = graph.stated(Relation::Implements(Anchor::Known)).filter(ported);
            let marked = worn.filter(move |row| Named::from(graph.item(row.object)).known() == Some(wanted));
            marked.map(|row| graph.item(row.subject).trimmed(Trim::Declared))
        };
        let declared = graph.stated(Relation::Declares).filter(ported).map(|row| graph.item(row.object));
        let traits = declared.filter(|item| item.kind() == Kind::Trait).cloned();
        let judge = RealAdapters {
            real: wearing(Known::Real).collect(),
            ports: traits.chain(wearing(Known::Ask)).collect(),
            programs: graph
                .read()
                .filter(|filing| filing.start == Start::Program)
                .map(|filing| &filing.krate)
                .collect(),
            built: packages.iter().map(|package| (&package.krate, package.built_over().collect())).collect(),
        };
        judge.found(program)
    }

    fn found(&self, program: &Program) -> Vec<Finding> {
        let holders: BTreeSet<Item> = self.real.iter().map(|item| item.crated(Grain::Whole)).collect();
        let open = |sighting: &Sighting<'_>| {
            let own = &sighting.filing.krate;
            let away = sighting.reached.kin(own) == Kin::Foreign;
            away && self.contract(sighting, &holders) == Contract::Open
        };
        let named = Sighting::named(program).filter(|sighting| {
            let Filing { start, place, krate, .. } = sighting.filing;
            let running = *place == Place::Tests && self.programs.contains(krate);
            *start != Start::Program && !running
        });
        let wiring = named.filter(open).filter_map(|sighting| {
            let reached = sighting.reached.trimmed(Trim::Declared);
            let real = self.real.get(&reached)?;
            let wired = Wired::Real { krate: Text::from(&real.crated(Grain::Whole)), named: Text::from(real) };
            Some(((sighting.line, Arc::clone(&sighting.filing.path), reached), sighting.line.found(&wired)))
        });
        let once: BTreeMap<_, _> = wiring.collect();
        let reaching =
            once.into_iter().map(|((_line, path, _reached), found)| found.in_file(Rule::RealAdapters, &path));
        let filled = Sighting::filling(&program.graph).filter(open).filter_map(|sighting| {
            let port = self.ports.get(&sighting.reached.trimmed(Trim::Declared))?;
            let double = Wired::Double { krate: Text::from(&port.crated(Grain::Whole)), named: Text::from(port) };
            Some(sighting.line.found(&double).in_file(Rule::RealAdapters, &sighting.filing.path))
        });
        reaching.chain(filled).collect()
    }

    fn contract(&self, sighting: &Sighting<'_>, holders: &BTreeSet<Item>) -> Contract {
        let Filing { krate, place, start, .. } = sighting.filing;
        let testing = *place == Place::Tests && *start != Start::Program && holders.contains(krate);
        let over = self.built.get(krate).is_some_and(|built| built.contains(&sighting.reached.crated(Grain::Whole)));
        if testing && over { Contract::Held } else { Contract::Open }
    }
}
