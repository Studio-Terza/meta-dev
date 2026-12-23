use std::sync::Arc;

use crate::finding::Finding;
use crate::resolved::Resolved;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct TargetOptouts;

impl TargetOptouts {
    pub(crate) const HEADLINE: &'static str = "every lib and bin target opts out of test, doctest and bench";
    const FIX: &'static str = "declare the target with test = false, doctest = false and bench = false";

    pub(crate) fn judged(_: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        let unopted = packages.iter().flat_map(|package| {
            let found = package.unopted.iter().map(|target| target.line.found(&target.name, TargetOptouts::FIX));
            found.map(|each| package.flagged(TargetOptouts::HEADLINE, each))
        });
        unopted.collect()
    }
}
