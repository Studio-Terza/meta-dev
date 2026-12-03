use std::sync::Arc;

use pipeline::Measure;

use crate::finding::{Finding, Findings};
use crate::gate::Gate;
use crate::hooks::Hooks;
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reads {
    All,
    Every,
    Ungated,
    Shipped,
}

pub(crate) trait Lint<'file>: Hooks + Sized {
    const HEADLINE: &'static str;
    const READS: Reads;

    type Fact: Measure + Send;

    fn new(source: &'file Source) -> Self;

    fn fact(self, source: &'file Source) -> Self::Fact;
}

pub(crate) trait Fact: Measure + Send {
    fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding>;
}

pub(crate) trait Reduction {
    const HEADLINE: &'static str;

    fn findings(packages: &[Arc<Package>]) -> Vec<Finding>;
}

impl Reads {
    pub(crate) fn admits(self, source: &Source) -> Option<&Source> {
        let admitted = match self {
            Reads::All => Some(source.gate()),
            Reads::Every | Reads::Ungated => source.gate().only(Gate::Entered),
            Reads::Shipped => source.gate().only(Gate::Entered).filter(|_entered| source.place() == Place::Shipped),
        };
        admitted.map(|_gate| source)
    }

    pub(crate) fn skipping(self, gate: Gate) -> Option<Gate> {
        match self {
            Reads::All | Reads::Every => None,
            Reads::Ungated | Reads::Shipped => gate.only(Gate::Skipped),
        }
    }
}

impl Fact for Findings {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        self.into_iter().collect()
    }
}

macro_rules! style {
    ($lint:ident, $reads:ident, $headline:literal) => {
        impl<'file> $crate::lint::Lint<'file> for $lint {
            const HEADLINE: &'static str = $headline;
            const READS: $crate::lint::Reads = $crate::lint::Reads::$reads;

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
