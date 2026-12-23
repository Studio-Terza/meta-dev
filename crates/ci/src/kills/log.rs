use std::collections::BTreeSet;

use file_ports::Text;
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::test_log::{TestLine, Verdict};
use json_derive::Ours;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use pipeline::{Stepping, Walk};

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Test {
    package: Package,
    binary: BinaryName,
    name: TestName,
}

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Package(Text);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BinaryName(Text);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TestName(Text);

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(crate) struct Binary {
    package: Package,
    binary: BinaryName,
}

#[derive(Debug, Default)]
pub(crate) struct Log {
    pub runs: Vec<Run>,
    pub differed: BTreeSet<Test>,
}

#[derive(Debug)]
pub(crate) struct Run {
    pub test: Test,
    pub verdict: Verdict,
}

#[derive(Debug, Default)]
struct Reading {
    binary: Option<Binary>,
    failing: Option<Test>,
    runs: Vec<Run>,
    differed: BTreeSet<Test>,
}

impl Log {
    pub(crate) fn read(text: &Text) -> Log {
        let reading = Walk::stepped(Reading::default(), Lines::from(text));
        Log { runs: reading.runs, differed: reading.differed }
    }
}

impl Stepping for Reading {
    type Item = Text;

    fn stepped(self, line: Text) -> Reading {
        let Reading { binary: running, failing, runs, differed } = self;
        match TestLine::read(&line) {
            Some(TestLine::Running { package, binary }) => {
                let found = Binary { package: Package(package), binary: BinaryName(binary) };
                Reading { binary: Some(found), failing: None, runs, differed }
            }
            Some(TestLine::Ran { name, verdict }) => {
                let run = running.as_ref().map(|at| Run { test: at.test(TestName(name)), verdict });
                Reading { binary: running, failing, runs: runs.into_iter().chain(run).collect(), differed }
            }
            Some(TestLine::Failing { name }) => {
                let named = running.as_ref().map(|at| at.test(TestName(name)));
                Reading { binary: running, failing: named, runs, differed }
            }
            Some(TestLine::Differed) => {
                let marked = differed.into_iter().chain(failing.clone()).collect();
                Reading { binary: running, failing, runs, differed: marked }
            }
            None => Reading { binary: running, failing, runs, differed },
        }
    }
}

impl Binary {
    fn test(&self, name: TestName) -> Test {
        Test { package: self.package.clone(), binary: self.binary.clone(), name }
    }
}
