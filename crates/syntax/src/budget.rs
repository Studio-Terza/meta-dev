use std::sync::Arc;

use pipeline::{Limit, Verdict};

use crate::claims::Place;
use crate::finding::{Findings, Line};
use crate::hooks::Hooks;
use crate::lint::{Fact, Lint, Telling};
use crate::rule::Rule;
use crate::source::Source;
use crate::workspace::Package;

#[derive(newtype_derive::Measure, Clone, Copy, Debug, Default)]
pub(crate) struct Budget {
    lines: usize,
    test_lines: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TestBudget;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Overspent {
    #[strum(
        to_string = "{test_lines} of {lines} lines are tests, at most {most}% may be",
        message = "cut test lines or test through fewer, table-driven cases"
    )]
    Tests { lines: usize, test_lines: usize, most: usize },
}

impl Budget {
    const PERCENT_OF_LINES: usize = 18;
    const WHOLE: usize = 100;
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
            let overspent = Overspent::Tests { lines, test_lines, most: Budget::PERCENT_OF_LINES };
            package.flagged(Rule::TestBudget, Line::new(Budget::LINE).found(&overspent))
        });
        found.into_iter().collect()
    }
}

impl Hooks for TestBudget {}

impl<'file> Lint<'file> for TestBudget {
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
