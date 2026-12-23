use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::{Joint, Text};
use pipeline::Measure;

use crate::claims::{Anchor, Item, Mark, Relation};
use crate::finding::Finding;
use crate::program::Program;
use crate::rule::Rule;
use crate::workspace::{Package, Stage};

#[derive(Debug)]
pub(crate) struct PortModel;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Foreign {
    #[strum(
        to_string = "pub use of {0}",
        message = "wrap what callers need in the port's own types instead of re-exporting the library"
    )]
    Leaked(Text),
    #[strum(
        to_string = "{named} is a foreign interface named in the code of {holders}",
        message = "confine it to one port crate that wraps it in our own types, and depend on that crate"
    )]
    Shared { named: Text, holders: Text },
}

impl PortModel {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let by_name: BTreeMap<&Item, &Arc<Package>> =
            packages.iter().map(|package| (&package.krate, package)).collect();
        let foreign = |krate: &Item, reached: &Item| {
            let package = by_name.get(krate).copied()?;
            Some((package.declares(reached)?, package))
        };
        let naming = || {
            let named = graph.stated(Relation::Names(Anchor::Known));
            named.map(|row| (row, graph.item(row.subject), graph.item(row.object)))
        };
        let signed = naming().filter_map(|(row, _subject, reached)| foreign(&graph.filing(row.file).krate, reached));
        let spoken = program
            .bodies
            .iter()
            .flat_map(|speech| speech.claims.iter().filter_map(|claim| foreign(&speech.filing.krate, &claim.object)));
        let staged = signed.chain(spoken).map(|(named, package)| (named, &package.krate));
        let once: BTreeSet<(Item, &Item)> = staged.collect();
        let grouped = once.into_iter().map(|(named, krate)| {
            let stage = by_name.get(krate).map_or(Stage::Run, |package| package.stage(packages));
            BTreeMap::from([((named, stage), BTreeSet::from([krate]))])
        });
        let namers: BTreeMap<(Item, Stage), BTreeSet<&Item>> = Measure::total(grouped);
        let crowded = namers.iter().filter(|(_foreign, holders)| holders.len() > 1);
        let shared = crowded.flat_map(|((named, _stage), holding)| {
            let holders = Joint::Listed.joining(holding.iter().map(|krate| Text::from(*krate)));
            let twice = Foreign::Shared { named: Text::from(named), holders };
            let declaring = holding.iter().filter_map(|name| by_name.get(name));
            let found = declaring.filter_map(|package| {
                let held = package.dependencies.iter().find(|dependency| dependency.krate == *named)?;
                Some(package.flagged(Rule::PortModel, held.line.found(&twice)))
            });
            found.collect::<Vec<Finding>>()
        });
        let shown = naming().filter(|(_row, subject, _reached)| subject.mark() == Some(Mark::Exported));
        let leaked = shown.filter_map(|(row, _subject, reached)| {
            let filing = graph.filing(row.file);
            let (_krate, _package) = foreign(&filing.krate, reached)?;
            Some(row.line.found(&Foreign::Leaked(Text::from(reached))).in_file(Rule::PortModel, &filing.path))
        });
        shared.chain(leaked).collect()
    }
}
