use std::sync::Arc;

use pipeline::Measure;

use crate::claims::Claims;
use crate::finding::{Finding, Findings};
use crate::hooks::Hooks;
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct Judge<Read> {
    reads: fn(&Read, &[Arc<Package>]) -> Vec<Finding>,
}

impl<Read> Judge<Read> {
    pub(crate) fn reading(reads: fn(&Read, &[Arc<Package>]) -> Vec<Finding>) -> Judge<Read> {
        Judge { reads }
    }

    pub(crate) fn judged(&self, read: &Read, packages: &[Arc<Package>]) -> Vec<Finding> {
        (self.reads)(read, packages)
    }
}

pub(crate) trait Lint<'file>: Hooks + Sized {
    const HEADLINE: &'static str;

    fn new(source: &'file Source) -> Self;
}

pub(crate) trait Telling<'file>: Lint<'file> {
    type Fact: Measure + Send;

    fn fact(self, source: &'file Source) -> Self::Fact;
}

pub(crate) trait Graph<'file>: Lint<'file> {
    fn claimed(&self, source: &'file Source) -> Claims;

    fn judged(graph: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding>;
}

pub(crate) trait Fact: Measure + Send {
    fn findings(self, packages: &[Arc<Package>]) -> Findings;
}

impl Fact for Findings {
    fn findings(self, _: &[Arc<Package>]) -> Findings {
        self
    }
}

macro_rules! style {
    ($lint:ident, $headline:literal) => {
        impl<'file> $crate::lint::Lint<'file> for $lint {
            const HEADLINE: &'static str = $headline;

            fn new(_: &'file $crate::source::Source) -> $lint {
                $lint::default()
            }
        }

        impl<'file> $crate::lint::Telling<'file> for $lint {
            type Fact = $crate::finding::Findings;

            fn fact(self, source: &'file $crate::source::Source) -> $crate::finding::Findings {
                source.flagged($headline, self.found)
            }
        }
    };
}

pub(crate) use style;
