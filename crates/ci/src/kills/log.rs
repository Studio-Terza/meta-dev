use std::collections::BTreeSet;
use std::convert::Infallible;
use std::str::FromStr;

use grammar::{Spelt, Unread, Whole};
use json_derive::{Foreign, Ours};
use logos::Logos;
use newtype_derive::{Deserialize, Display, Serialize};
use pipeline::{Measure, Stepping, Walk};

use crate::kills::outcomes::Fate;
use crate::kills::report::Matrix;

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Test {
    package: Package,
    binary: BinaryName,
    name: TestName,
}

#[derive(Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Package(String);

#[derive(Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BinaryName(String);

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TestName(String);

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(crate) struct Binary {
    package: Package,
    binary: BinaryName,
}

#[derive(Foreign, Debug, Default)]
pub(crate) struct Log {
    binary: Option<Binary>,
    failing: Option<Test>,
    ran: BTreeSet<Test>,
    failed: BTreeSet<Test>,
    differed: BTreeSet<Test>,
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Logged {
    #[regex(r" *Running `[^` \n]+`", |line| Binary::spelled(line.slice()))]
    Running(Binary),
    #[regex(r"test [^ \n]+ \.\.\. (ok|ignored,?( [^\n]*)?)", |line| TestName::spelled(line.slice()), allow_greedy = true)]
    Ran(TestName),
    #[regex(r"test [^ \n]+ \.\.\. FAILED", |line| TestName::spelled(line.slice()))]
    Failed(TestName),
    #[regex(r"---- [^ \n]+ stdout ----", |line| TestName::spelled(line.slice()))]
    Failing(TestName),
    #[regex("(Error: )?golden-differs")]
    Differed,
    #[regex(r"[^\n]+", allow_greedy = true, priority = 1)]
    #[token("\n")]
    Other,
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
#[logos(skip " ")]
enum Worded {
    #[regex("[^ ]+", |word| TestName(word.slice().to_owned()))]
    Word(TestName),
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
#[logos(skip "[/`]")]
enum Stepped {
    #[token("build")]
    Build,
    #[token("out")]
    Out,
    #[regex("[0-9a-f]{16}", priority = 40)]
    Hash,
    #[regex("[^/`]+-[0-9a-f]{16}", |file| {
        let named = file.slice().len() - "-0123456789abcdef".len();
        file.slice().get(..named).map(|name| BinaryName(name.to_owned()))
    }, priority = 50)]
    File(BinaryName),
    #[regex("[^/`]+", |step| Package(step.slice().to_owned()))]
    Named(Package),
}

impl FromStr for Log {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Log, Infallible> {
        Ok(Walk::stepped(Log::default(), Whole::known(text)))
    }
}

impl Log {
    pub(crate) fn matrix(self, fate: Fate) -> Matrix {
        let seen = Matrix::seen(self.ran);
        match fate {
            Fate::Inventory => seen,
            Fate::Caught(mutant) => seen.joined(Matrix::caught(&mutant, self.failed, self.differed)),
            Fate::Missed(mutant) => seen.joined(Matrix::missed(mutant)),
            Fate::Unviable(mutant) => seen.joined(Matrix::unviable(mutant)),
        }
    }
}

impl Stepping for Log {
    type Item = Logged;

    fn stepped(self, line: Logged) -> Log {
        let running = self.binary.clone();
        let at = |name: TestName| running.map(|binary| binary.test(name));
        match line {
            Logged::Running(binary) => Log { binary: Some(binary), failing: None, ..self },
            Logged::Ran(name) => Log { ran: self.ran.into_iter().chain(at(name)).collect(), ..self },
            Logged::Failed(name) => Log { failed: self.failed.into_iter().chain(at(name)).collect(), ..self },
            Logged::Failing(name) => Log { failing: at(name), ..self },
            Logged::Differed => {
                Log { differed: self.differed.into_iter().chain(self.failing.clone()).collect(), ..self }
            }
            Logged::Other => self,
        }
    }
}

impl FromStr for TestName {
    type Err = Unread;

    fn from_str(line: &str) -> Result<TestName, Unread> {
        Whole::known(line).into_iter().nth(1).map(|Worded::Word(name)| name).ok_or(Unread)
    }
}

impl FromStr for Binary {
    type Err = Unread;

    fn from_str(line: &str) -> Result<Binary, Unread> {
        let steps: Vec<Stepped> = Whole::lexed(line).ok_or(Unread)?;
        match steps.as_slice() {
            [.., Stepped::Build, Stepped::Named(package), Stepped::Hash, Stepped::Out, Stepped::File(binary)] => {
                Ok(Binary { package: package.clone(), binary: binary.clone() })
            }
            _unread => Err(Unread),
        }
    }
}

impl Binary {
    fn test(self, name: TestName) -> Test {
        Test { package: self.package, binary: self.binary, name }
    }
}
