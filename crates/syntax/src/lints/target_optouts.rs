use std::sync::Arc;

use graph::Program;
use workspace::{Lacking, Package, Unopted};

use crate::finding::Finding;
use crate::rule::Rule;

#[derive(Debug)]
pub(crate) struct TargetOptouts;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Building<'held> {
    #[strum(to_string = "{0}", message = "declare the target with test = false, doctest = false and bench = false")]
    Unopted(&'held Unopted),
}

impl TargetOptouts {
    pub(crate) fn judged(_: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let unopted = packages.iter().flat_map(|package| {
            package.lacking.iter().map(|Lacking { problem, line }| {
                Rule::TargetOptouts.found(&package.manifest, *line, &Building::Unopted(problem))
            })
        });
        unopted.collect()
    }
}
