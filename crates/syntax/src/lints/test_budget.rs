use std::sync::Arc;

use graph::{Line, Place, Program};
use number_ports::{Count, Permille};
use pipeline::Measure;
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;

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
        let spent = Overspent::Tests { lines, tests, most };
        Vec::from_iter(over.map(|package| Rule::TestBudget.found(&package.manifest, Line::default(), &spent)))
    }
}
