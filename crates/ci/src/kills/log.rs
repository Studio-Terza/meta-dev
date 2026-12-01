use derive::Ours;
use file_ports::Text;
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::test_log::{TestLine, Verdict};
use newtype::{Deserialize, Display, Newtype, Serialize};

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Test {
    package: Package,
    binary: BinaryName,
    name: TestName,
}

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Package(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BinaryName(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TestName(String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Binary {
    package: Package,
    binary: BinaryName,
}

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

    pub(crate) fn binary(&self) -> Binary {
        Binary { package: self.package.clone(), binary: self.binary.clone() }
    }
}

impl Log {
    pub(crate) fn read(text: &Text) -> Log {
        let lines = Lines::from(text.read()).into_iter();
        let reading = lines.fold(Reading::default(), |reading, line| reading.line(TestLine::read(&line)));
        Log { runs: reading.runs }
    }
}

impl Reading {
    fn line(mut self, read: Option<TestLine<'_>>) -> Reading {
        match read {
            Some(TestLine::Running { package, binary }) => {
                let found =
                    Binary { package: Package(String::from(package)), binary: BinaryName(String::from(binary)) };
                Reading { binary: Some(found), ..self }
            }
            Some(TestLine::Ran { name, verdict }) => {
                let run =
                    self.binary.as_ref().map(|binary| Run { test: binary.test(TestName(String::from(name))), verdict });
                self.runs.extend(run);
                self
            }
            None => self,
        }
    }
}

impl Binary {
    pub(crate) fn new(package: Package, binary: BinaryName) -> Binary {
        Binary { package, binary }
    }

    pub(crate) fn package(&self) -> &Package {
        &self.package
    }

    fn test(&self, name: TestName) -> Test {
        Test { package: self.package.clone(), binary: self.binary.clone(), name }
    }
}

impl std::fmt::Display for Binary {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}/{}", self.package, self.binary)
    }
}
