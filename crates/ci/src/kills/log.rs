use derive::Ours;
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::test_log::{TestLine, Verdict};
use newtype::{Deserialize, Newtype, Serialize};

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Test {
    package: Package,
    binary: BinaryName,
    name: TestName,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Package(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct BinaryName(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TestName(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Golden,
    Other,
}

#[derive(Debug, Default)]
pub(crate) struct Log {
    pub runs: Vec<Run>,
}

#[derive(Debug)]
pub(crate) struct Run {
    pub test: Test,
    pub verdict: Verdict,
}

#[derive(Debug)]
struct Binary {
    package: String,
    binary: String,
}

#[derive(Debug, Default)]
struct Reading {
    binary: Option<Binary>,
    runs: Vec<Run>,
}

impl Test {
    const GOLDEN: &'static str = "golden";

    pub(crate) fn kind(&self) -> Kind {
        if self.name.0.contains(Test::GOLDEN) { Kind::Golden } else { Kind::Other }
    }

    pub(crate) fn binary(&self) -> [&str; 2] {
        [&self.package.0, &self.binary.0]
    }
}

impl Log {
    pub(crate) fn read(text: &str) -> Log {
        let reading = Lines::from(text).into_iter().fold(Reading::default(), |reading, line| reading.line(&line));
        Log { runs: reading.runs }
    }
}

impl Reading {
    fn line(mut self, line: &str) -> Reading {
        match TestLine::read(line) {
            Some(TestLine::Running { package, binary }) => {
                Reading { binary: Some(Binary { package: package.to_owned(), binary: binary.to_owned() }), ..self }
            }
            Some(TestLine::Ran { name, verdict }) => {
                let run = self.binary.as_ref().map(|binary| Run { test: binary.test(name), verdict });
                self.runs.extend(run);
                self
            }
            None => self,
        }
    }
}

impl Binary {
    fn test(&self, name: &str) -> Test {
        Test {
            package: Package(self.package.clone()),
            binary: BinaryName(self.binary.clone()),
            name: TestName(name.to_owned()),
        }
    }
}
