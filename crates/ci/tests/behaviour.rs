use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;
use std::slice::Iter;

use ci::Cli;
use console_ports::{Argument, Complaint, Shown};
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
    heard: Vec<Answered>,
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

#[derive(Debug)]
struct Recorder<'case> {
    heard: RefCell<Iter<'case, Answered>>,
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
    let drifted: Vec<Shown> = cases.case.iter().filter_map(|case| case.drifted(start)).collect();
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
    fn answered(&self, asked: &Asked, _now: Wall) -> Result<Answered, Exhausted> {
        self.asked.borrow_mut().joining(vec![asked.clone()]);
        self.heard.borrow_mut().next().cloned().ok_or(Exhausted)
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Option<Shown> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.inner()))).collect();
        let recorder = Recorder { heard: RefCell::new(self.heard.iter()), asked: RefCell::default() };
        let answer = Cli::from_args(&arguments).recorded(start, &recorder);
        let asked = recorder.asked.into_inner();
        let leaves: Vec<&Asked> = asked
            .iter()
            .flat_map(|ask| match ask {
                Asked::All(each) => each.iter().collect(),
                single => vec![single],
            })
            .collect();
        let filed = |filing: Filing| -> BTreeMap<Named, Contents> {
            leaves
                .iter()
                .filter_map(|ask| match (*ask, filing) {
                    (Asked::Wrote(path, text), Filing::Written) | (Asked::Appended(path, text), Filing::Appended) => {
                        Some((Named(path.inner().clone()), Contents(text.read().to_owned())))
                    }
                    _ => None,
                })
                .collect()
        };
        let [written, appended] = [Filing::Written, Filing::Appended].map(filed);
        let ran: Vec<Spoken> = asked.iter().flat_map(Case::calls).collect();
        let out = AsRef::<Shown>::as_ref(&answer).read();
        let err = AsRef::<Complaint>::as_ref(&answer).read();
        let kept = |expected: &BTreeMap<Named, Contents>, seen: &BTreeMap<Named, Contents>| {
            expected.iter().all(|(path, text)| seen.get(path) == Some(text))
        };
        let held = answer.code() == ExitCode::from(self.code.0)
            && out.get(..self.out.0.len()) == Some(self.out.0.as_str())
            && err.get(..self.err.0.len()) == Some(self.err.0.as_str())
            && kept(&self.written, &written)
            && kept(&self.appended, &appended)
            && ran.get(..self.ran.len()) == Some(self.ran.as_slice());
        let drift = || {
            let said =
                format!("{:?}: exit {:?}\n{out}{err}{written:?}{appended:?}{ran:?}", self.arguments, answer.code());
            Shown::said(said)
        };
        (!held).then(drift)
    }

    fn calls(ask: &Asked) -> Vec<Spoken> {
        match ask {
            Asked::Ran(calls) => calls.iter().map(Spoken::said).collect(),
            Asked::All(asks) => asks.iter().flat_map(Case::calls).collect(),
            _ => Vec::new(),
        }
    }
}

impl Spoken {
    fn said(call: &Call) -> Spoken {
        let program = [call.program().to_owned()];
        let said = program.into_iter().chain(call.arguments().iter().cloned());
        Spoken::new(said.map(Word::new).collect())
    }
}
