use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;
use std::slice::Iter;

use ci::Cli;
use console_ports::{Argument, Shown};
use dispatch_ports::Call;
use file_ports::Location;
use machine::{Answered, Answerer, Asked, Exhausted};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype};
use pipeline::Measure;
use test_failure::{Failed, Passed};
use timer_ports::Wall;

use ports::Word;

#[derive(Debug, serde::Deserialize)]
struct Fixture {
    case: Vec<Case>,
}

#[derive(Debug, serde::Deserialize)]
struct Case {
    arguments: Vec<Word>,
    #[serde(default)]
    heard: Vec<Turn>,
    code: Code,
    #[serde(default)]
    out: Contents,
    #[serde(default)]
    err: Contents,
    #[serde(default)]
    written: BTreeMap<Named, Contents>,
    #[serde(default)]
    appended: BTreeMap<Named, Contents>,
    #[serde(default)]
    ran: Vec<Spoken>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Turn {
    Many {
        #[serde(rename = "All")]
        all: Vec<Answered>,
    },
    One(Answered),
}

#[derive(Debug)]
struct Recorder<'case> {
    heard: RefCell<Iter<'case, Turn>>,
    asked: RefCell<Vec<Asked>>,
}

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Spoken(Vec<Word>);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(Location);

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
struct Contents(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Code(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filing {
    Written,
    Appended,
}

#[test]
fn every_case_exits_prints_and_writes_as_expected() -> Result<ExitCode, Failed> {
    let cases: Fixture = test_failure::cases!("tests/cases.toml")?;
    let start = Wall::now();
    let judged = cases.case.iter().map(|case| case.drifted(start)).collect::<Result<Vec<Option<Shown>>, Failed>>()?;
    let drifted: Vec<Shown> = judged.into_iter().flatten().collect();
    Passed::equal(&drifted, &Vec::new())
}

#[test]
fn the_ci_binary_wires_the_real_ports_and_refuses_arguments_it_cannot_read() -> Result<ExitCode, Failed> {
    let ran = ports::Binary::ran(&[Word::new(String::from("unknown"))])?;
    let err = Contents(String::from_utf8(ran.stderr)?);
    let usage = "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n";
    Passed::equal(&(ran.status.code(), err.0.get(..usage.len())), &(Some(1), Some(usage)))
}

mod ports {
    use std::io;
    use std::process::{Command, Output};

    use newtype_derive::{Deserialize, Newtype};

    #[derive(Debug)]
    pub(crate) struct Binary;

    #[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Word(String);

    impl Binary {
        pub(crate) fn ran(arguments: &[Word]) -> io::Result<Output> {
            Command::new(env!("CARGO_BIN_EXE_ci")).args(arguments.iter().map(|word| &word.0)).output()
        }
    }
}

impl Answerer for Recorder<'_> {
    fn answered(&self, asked: &[Asked], _now: Wall) -> Result<Vec<Answered>, Exhausted> {
        self.asked.borrow_mut().joining(asked.to_vec());
        match self.heard.borrow_mut().next().ok_or(Exhausted)? {
            Turn::Many { all } => Ok(all.clone()),
            Turn::One(answered) => Ok(vec![answered.clone()]),
        }
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Result<Option<Shown>, Failed> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.inner()))).collect();
        let recorder = Recorder { heard: RefCell::new(self.heard.iter()), asked: RefCell::default() };
        let answer = Cli::from_args(&arguments).recorded(start, &recorder);
        let asked = recorder.asked.into_inner();
        let filed = |filing: Filing| -> BTreeMap<Named, Contents> {
            asked
                .iter()
                .filter_map(|ask| match (ask, filing) {
                    (Asked::Wrote(path, text), Filing::Written) | (Asked::Appended(path, text), Filing::Appended) => {
                        Some((Named(path.clone()), Contents(text.read().to_owned())))
                    }
                    _ => None,
                })
                .collect()
        };
        let [written, appended] = [Filing::Written, Filing::Appended].map(filed);
        let ran: Vec<Spoken> = asked.iter().flat_map(Case::calls).collect();
        let [mut shown, mut complained] = [Vec::new(), Vec::new()];
        let code = answer.written(&mut shown, &mut complained);
        let (out, err) = (String::from_utf8(shown)?, String::from_utf8(complained)?);
        let kept = |expected: &BTreeMap<Named, Contents>, seen: &BTreeMap<Named, Contents>| {
            expected.iter().all(|(path, text)| seen.get(path) == Some(text))
        };
        let held = code == ExitCode::from(self.code.0)
            && out.get(..self.out.0.len()) == Some(self.out.0.as_str())
            && err.get(..self.err.0.len()) == Some(self.err.0.as_str())
            && kept(&self.written, &written)
            && kept(&self.appended, &appended)
            && ran.get(..self.ran.len()) == Some(self.ran.as_slice());
        let drift = || {
            let said = format!("{:?}: exit {code:?}\n{out}{err}{written:?}{appended:?}{ran:?}", self.arguments);
            Shown::said(said)
        };
        Ok((!held).then(drift))
    }

    fn calls(ask: &Asked) -> Vec<Spoken> {
        match ask {
            Asked::Ran(calls) => calls.iter().map(Spoken::said).collect(),
            _ => Vec::new(),
        }
    }
}

impl Spoken {
    fn said(call: &Call) -> Spoken {
        let command = call.command();
        let said = [command.get_program()].into_iter().chain(command.get_args());
        Spoken::new(said.map(|word| Word::new(word.to_string_lossy().into_owned())).collect())
    }
}
