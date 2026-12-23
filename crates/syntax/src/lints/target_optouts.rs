use std::sync::Arc;

use file_ports::Text;

use crate::finding::Finding;
use crate::resolved::Resolved;
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct TargetOptouts;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Building<'held> {
    #[strum(to_string = "{0}", message = "declare the target with test = false, doctest = false and bench = false")]
    Unopted(&'held Text),
}

impl TargetOptouts {
    pub(crate) fn judged(_: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        let unopted = packages.iter().flat_map(|package| {
            let found = package.unopted.iter().map(|target| target.line.found(&Building::Unopted(&target.name)));
            found.map(|each| package.flagged(Rule::TargetOptouts, each))
        });
        unopted.collect()
    }
}
