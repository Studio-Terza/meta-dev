use std::sync::Arc;

use pipeline::Measure;

use crate::claims::Claims;
use crate::finding::{Finding, Findings};
use crate::hooks::Hooks;
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Judge {
    reads: for<'held, 'read, 'named> fn(&'read Resolved<'held>, &'named [Arc<Package>]) -> Vec<Finding>,
}

impl Judge {
    pub(crate) fn of<'file, Read: Graph<'file>>() -> Judge {
        Judge { reads: Read::judged }
    }

    pub(crate) fn judged(self, resolved: &Resolved<'_>, packages: &[Arc<Package>]) -> Vec<Finding> {
        (self.reads)(resolved, packages)
    }
}

pub(crate) trait Lint<'file>: Hooks + Sized {
    const HEADLINE: &'static str;

    type Fact: Measure + Send;

    fn new(source: &'file Source) -> Self;

    fn fact(self, source: &'file Source) -> Self::Fact;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reads {
    Declarations,
    Names,
}

pub(crate) trait Graph<'file>: Lint<'file> {
    const READS: Reads;

    fn claimed(&self, source: &'file Source) -> Claims;

    fn judged(resolved: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding>;
}

pub(crate) trait Fact: Measure + Send {
    fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding>;
}

impl Fact for Findings {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        self.into_iter().collect()
    }
}

macro_rules! style {
    ($lint:ident, $headline:literal) => {
        impl<'file> $crate::lint::Lint<'file> for $lint {
            const HEADLINE: &'static str = $headline;

            type Fact = $crate::finding::Findings;

            fn new(_: &'file $crate::source::Source) -> $lint {
                $lint::default()
            }

            fn fact(self, source: &'file $crate::source::Source) -> $crate::finding::Findings {
                $crate::finding::Findings::found($headline, source.shown(), self.found)
            }
        }
    };
}

pub(crate) use style;
