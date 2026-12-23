use std::collections::BTreeSet;
use std::sync::Arc;

use claims::{Item, Kind, Line};
use file_ports::{Location, Text};
use graph::Program;
use json_ports::Switch;
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;
use crate::used::Use;

#[derive(Debug)]
pub(crate) struct UnreadSources;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Unread {
    #[strum(
        to_string = "no target reaches this source, so no lint reads it",
        message = "declare the module, give its package a target or a place in the workspace, or delete it; a derive names the sources that are data"
    )]
    Unreached,
    #[strum(
        to_string = "a derive reads this file and the build does not track it",
        message = "give the package a build script, so a change to any of its files builds it again"
    )]
    Untracked,
}

impl UnreadSources {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let naming = || Use::every(program).filter(|used| used.reached.kind() == Kind::Data);
        let data: BTreeSet<Location> = naming()
            .filter_map(|used| Some(used.filing.path.parent()?.join(&Text::from(used.reached)).normalized()))
            .collect();
        let held = |path: &Location| path.normalized().ancestors().any(|above| data.contains(&above));
        let unread = program.unreached.iter().filter(|path| !held(path));
        let unreached = unread.map(|path| Rule::UnreadSources.found(path, Line::default(), &Unread::Unreached));
        let scripted = packages.iter().filter(|package| package.build_script == Switch::On);
        let tracked: BTreeSet<&Item> = scripted.map(|package| &package.krate).collect();
        let stale = naming().filter(|used| !tracked.contains(&used.filing.krate));
        let untracked = stale.map(|used| Rule::UnreadSources.found(&used.filing.path, used.line, &Unread::Untracked));
        unreached.chain(untracked).collect()
    }
}
