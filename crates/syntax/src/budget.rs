use std::sync::Arc;

use pipeline::{Limit, Verdict};

use crate::claims::Place;
use crate::finding::{Findings, Line};
use crate::hooks::{Hooks, Nodes};
use crate::lint::{Fact, Lint, Telling};
use crate::source::Source;
use crate::workspace::Package;

#[derive(newtype_derive::Measure, Clone, Copy, Debug, Default)]
pub(crate) struct Budget {
    lines: usize,
    test_lines: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TestBudget;

impl Budget {
    const PERCENT_OF_LINES: usize = 18;
    const WHOLE: usize = 100;
    const FIX: &'static str = "cut test lines or test through fewer, table-driven cases";
    const LINE: usize = 1;

    fn verdict(self) -> Verdict {
        Limit::at(self.lines * Budget::PERCENT_OF_LINES).judged(&(self.test_lines * Budget::WHOLE))
    }
}

impl Fact for Budget {
    fn findings(self, packages: &[Arc<Package>]) -> Findings {
        let over = packages.first().filter(|_package| self.verdict() == Verdict::Over);
        let found = over.map(|package| {
            let Budget { lines, test_lines } = self;
            let said =
                format_args!("{test_lines} of {lines} lines are tests, at most {}% may be", Budget::PERCENT_OF_LINES);
            package.flagged(TestBudget::HEADLINE, Line::new(Budget::LINE).found(said, Budget::FIX))
        });
        found.into_iter().collect()
    }
}

impl Hooks for TestBudget {
    const READS: Nodes = Nodes::of(&[]);
}

impl<'file> Lint<'file> for TestBudget {
    const HEADLINE: &'static str = "test budget";

    fn new(_: &'file Source) -> TestBudget {
        TestBudget
    }
}

impl<'file> Telling<'file> for TestBudget {
    type Fact = Budget;

    fn fact(self, source: &'file Source) -> Budget {
        let lines = source.text().bytes().filter(|byte| *byte == b'\n').count();
        let test_lines = match source.place() {
            Place::Shipped => 0,
            Place::Tests | Place::Elsewhere => lines,
        };
        Budget { lines, test_lines }
    }
}
