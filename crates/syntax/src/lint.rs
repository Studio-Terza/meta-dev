use std::sync::Arc;

use pipeline::Measure;

use crate::finding::Findings;
use crate::headline::Headline;
use crate::hooks::Hooks;
use crate::source::Source;
use crate::workspace::Package;

pub(crate) trait Lint<'file>: Hooks + Sized {
    const HEADLINE: Headline;

    fn new(source: &'file Source) -> Self;
}

pub(crate) trait Telling<'file>: Lint<'file> {
    type Fact: Measure + Send;

    fn fact(self, source: &'file Source) -> Self::Fact;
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
    ($lint:ident) => {
        impl<'file> $crate::lint::Lint<'file> for $lint {
            const HEADLINE: $crate::headline::Headline = $crate::headline::Headline::$lint;

            fn new(_: &'file $crate::source::Source) -> $lint {
                $lint::default()
            }
        }

        impl<'file> $crate::lint::Telling<'file> for $lint {
            type Fact = $crate::finding::Findings;

            fn fact(self, source: &'file $crate::source::Source) -> $crate::finding::Findings {
                source.findings($crate::headline::Headline::$lint, self.found)
            }
        }
    };
}

pub(crate) use style;
