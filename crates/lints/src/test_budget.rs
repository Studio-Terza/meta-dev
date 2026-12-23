use std::sync::Arc;

use claims::{Line, Place};
use graph::Program;
use number_ports::{Count, Permille};
use pipeline::Measure;
use toml_derive::Configured;
use toml_ports::{Configured, Unread};
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("test_budget.toml")]
pub(crate) struct TestBudget {
    most: Permille,
}

#[derive(strum::Display, strum::EnumMessage, Debug)]
enum Overspent {
    #[strum(
        to_string = "{tests} of {lines} lines are tests, at most {most} in a thousand may be",
        message = "cut test lines or test through fewer, table-driven cases"
    )]
    Tests { lines: Count, tests: Count, most: Permille },
    #[strum(to_string = "the test budget does not read: {0}", message = "write the share it may spend")]
    Unread(Unread),
}

impl TestBudget {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let files = || program.graph.read();
        let lines = Count::total(files().map(|filing| filing.lines));
        let tests = Count::total(files().filter(|filing| filing.place == Place::Tests).map(|filing| filing.lines));
        let spent = match TestBudget::configured() {
            Ok(TestBudget { most }) => {
                (Permille::of(tests, lines) > most).then_some(Overspent::Tests { lines, tests, most })
            }
            Err(unread) => Some(Overspent::Unread(unread)),
        };
        let first = spent.zip(packages.first());
        Vec::from_iter(first.map(|(over, package)| Rule::TestBudget.found(&package.manifest, Line::default(), &over)))
    }
}
