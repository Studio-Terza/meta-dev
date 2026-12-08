use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use ci::Cli;
use console_ports::{Argument, Complaint, Shown};
use dispatch_ports::{Call, Ended, Ran, SystemShell};
use file_ports::Location;
use machine::{Answered, Asked, Played};
use newtype::{Deserialize, Newtype, Wrapping};
use port_core::Run;
use test_failure::{Failed, Passed};
use timer_ports::{Timeout, Wall};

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
}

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
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let call = Call::new(env!("CARGO_BIN_EXE_ci"), vec![String::from("unknown")], here, Timeout::new(30));
    let ran = Run::root().port(SystemShell).ask(call)?;
    let Ran::Failed(_printed, complained, ended) = ran else {
        return Err(Failed::from(format_args!("the ci binary accepted an unknown argument: {ran:?}")));
    };
    let usage = "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n";
    Passed::equal(
        &(ended, complained.read().get(..usage.len())),
        &(Ended::Coded(dispatch_ports::Code::new(1)), Some(usage)),
    )
}

mod ports {
    use newtype::{Deserialize, Newtype};

    #[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Word(String);
}

impl Case {
    fn drifted(&self, start: Wall) -> Option<Shown> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.inner()))).collect();
        let Played { asked, ended } = Cli::from_args(&arguments).recorded(start, &self.heard);
        let filed = |filing: Filing| -> BTreeMap<Named, Contents> {
            asked
                .iter()
                .filter_map(|ask| match (ask, filing) {
                    (Asked::Wrote(path, text), Filing::Written) | (Asked::Appended(path, text), Filing::Appended) => {
                        Some((Named(path.inner().clone()), Contents(text.read().to_owned())))
                    }
                    _ => None,
                })
                .collect()
        };
        let [written, appended] = [Filing::Written, Filing::Appended].map(filed);
        let Some(answer) = ended else {
            return Some(Shown::said(format!("{:?}: unanswered after {asked:?}", self.arguments)));
        };
        let out = AsRef::<Shown>::as_ref(&answer).read();
        let err = AsRef::<Complaint>::as_ref(&answer).read();
        let kept = |expected: &BTreeMap<Named, Contents>, seen: &BTreeMap<Named, Contents>| {
            expected.iter().all(|(path, text)| seen.get(path) == Some(text))
        };
        let held = answer.code() == ExitCode::from(self.code.0)
            && out.get(..self.out.0.len()) == Some(self.out.0.as_str())
            && err.get(..self.err.0.len()) == Some(self.err.0.as_str())
            && kept(&self.written, &written)
            && kept(&self.appended, &appended);
        let drift = || {
            Shown::said(format!("{:?}: exit {:?}\n{out}{err}{written:?}{appended:?}", self.arguments, answer.code()))
        };
        (!held).then(drift)
    }
}
