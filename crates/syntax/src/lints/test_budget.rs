use std::sync::Arc;

use number_ports::{Count, Permille};
use pipeline::Measure;

use crate::finding::{Finding, Line};
use crate::heard::Place;
use crate::program::Program;
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct TestBudget;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Overspent {
    #[strum(
        to_string = "{tests} of {lines} lines are tests, at most {most} in a thousand may be",
        message = "cut test lines or test through fewer, table-driven cases"
    )]
    Tests { lines: Count, tests: Count, most: Permille },
}

impl TestBudget {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let files = || program.graph.read();
        let lines = Count::total(files().map(|filing| filing.lines));
        let tests = Count::total(files().filter(|filing| filing.place == Place::Tests).map(|filing| filing.lines));
        let most = Permille::new(180);
        let over = packages.first().filter(|_package| Permille::of(tests, lines) > most);
        let first = Line::new(Count::new(1));
        let found = over
            .map(|package| package.flagged(Rule::TestBudget, first.found(&Overspent::Tests { lines, tests, most })));
        Vec::from_iter(found)
    }
}
