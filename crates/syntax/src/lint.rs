use std::sync::Arc;

use pipeline::Measure;

use crate::afforded::Afforded;
use crate::claims::Claims;
use crate::finding::{Finding, Findings};
use crate::hooks::Hooks;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Judge {
    reads: for<'held, 'named> fn(&'held Afforded<'held>, &'named [Arc<Package>]) -> Vec<Finding>,
}

impl Judge {
    pub(crate) fn reading(reads: fn(&Afforded<'_>, &[Arc<Package>]) -> Vec<Finding>) -> Judge {
        Judge { reads }
    }

    pub(crate) fn judged(self, afforded: &Afforded<'_>, packages: &[Arc<Package>]) -> Vec<Finding> {
        (self.reads)(afforded, packages)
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

    fn judged(afforded: &Afforded<'_>, packages: &[Arc<Package>]) -> Vec<Finding>;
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

            fn new(_: &'file $crate::source::Source) -> $lint {
                $lint::default()
            }
        }

        impl<'file> $crate::lint::Telling<'file> for $lint {
            type Fact = $crate::finding::Findings;

            fn fact(self, source: &'file $crate::source::Source) -> $crate::finding::Findings {
                $crate::finding::Findings::found($headline, source.shown(), self.found)
            }
        }
    };
}

pub(crate) use style;
