use std::sync::Arc;

use number_ports::{Count, Permille};

use crate::claims::Place;
use crate::finding::{Findings, Line};
use crate::hooks::Hooks;
use crate::lint::{Fact, Lint, Telling};
use crate::rule::Rule;
use crate::source::Source;
use crate::workspace::Package;

#[derive(newtype_derive::Measure, Clone, Copy, Debug, Default)]
pub(crate) struct Budget {
    lines: Count,
    test_lines: Count,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TestBudget;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Overspent {
    #[strum(
        to_string = "{test_lines} of {lines} lines are tests, at most {most} in a thousand may be",
        message = "cut test lines or test through fewer, table-driven cases"
    )]
    Tests { lines: Count, test_lines: Count, most: Permille },
}

impl Fact for Budget {
    fn findings(self, packages: &[Arc<Package>]) -> Findings {
        let Budget { lines, test_lines } = self;
        let most = Permille::new(180);
        let over = packages.first().filter(|_package| Permille::of(test_lines, lines) > most);
        let found = over.map(|package| {
            package.flagged(
                Rule::TestBudget,
                Line::new(Count::new(1)).found(&Overspent::Tests { lines, test_lines, most }),
            )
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
        let lines = source.text(|text| Count::of(text.as_ref().bytes().filter(|byte| *byte == b'\n')));
        let test_lines = match source.place() {
            Place::Shipped => Count::default(),
            Place::Tests | Place::Elsewhere => lines,
        };
        Budget { lines, test_lines }
    }
}
