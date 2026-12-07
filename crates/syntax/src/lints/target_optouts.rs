use std::sync::Arc;

use crate::finding::{Finding, Found};
use crate::lint::Fact;
use crate::workspace::{Listing, Package, Unopted};

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct TargetOptouts {}
}

impl TargetOptouts {
    pub(crate) const HEADLINE: &'static str = "every lib and bin target opts out of test, doctest and bench";
    const FIX: &'static str = "declare the target with test = false, doctest = false and bench = false";
}

impl Fact for TargetOptouts {
    fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding> {
        packages
            .iter()
            .flat_map(|package| {
                Unopted::listed(package).iter().map(|target| {
                    Found::at(target.line(), target.name(), TargetOptouts::FIX)
                        .in_file(TargetOptouts::HEADLINE, package.manifest())
                })
            })
            .collect()
    }
}
