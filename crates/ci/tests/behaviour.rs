use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ci::Cli;
use console_ports::{Complaint, Shown};
use machine::{Answered, Asked, Played};
use serde::Deserialize;
use test_failure::{Cases, Failed, Passed};
use timer_ports::Wall;

const CASES: &str = "tests/cases.toml";

#[derive(Debug, Deserialize)]
struct Fixture {
    case: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    arguments: Vec<String>,
    #[serde(default)]
    heard: Vec<Answered>,
    code: u8,
    #[serde(default)]
    out: String,
    #[serde(default)]
    err: String,
    #[serde(default)]
    written: BTreeMap<PathBuf, String>,
    #[serde(default)]
    appended: BTreeMap<PathBuf, String>,
}

#[test]
fn every_case_exits_prints_and_writes_as_expected() -> Result<ExitCode, Failed> {
    let cases: Fixture = Cases::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(CASES))?;
    let start = Wall::now();
    let drifted: Vec<String> = cases.case.iter().filter_map(|case| case.drifted(start)).collect();
    Passed::equal(&drifted, &Vec::new())
}

#[test]
fn the_ci_binary_wires_the_real_ports_and_refuses_arguments_it_cannot_read() -> Result<ExitCode, Failed> {
    let ran = ports::Ci::ran(&["unknown"])?;
    let err = String::from_utf8(ran.stderr)?;
    let usage = "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n";
    Passed::equal(&(ran.status.code(), err.get(..usage.len())), &(Some(1), Some(usage)))
}

mod ports {
    use std::process::{Command, Output};
    use test_failure::Failed;

    #[derive(Debug)]
    pub struct Ci;

    impl Ci {
        pub fn ran(arguments: &[&str]) -> Result<Output, Failed> {
            Ok(Command::new(env!("CARGO_BIN_EXE_ci")).args(arguments).output()?)
        }
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Option<String> {
        let arguments: Vec<OsString> = self.arguments.iter().map(OsString::from).collect();
        let Played { asked, ended } = Cli::from_args(&arguments).recorded(start, &self.heard);
        let filed = |appending: bool| -> BTreeMap<PathBuf, String> {
            asked
                .iter()
                .filter_map(|ask| match (ask, appending) {
                    (Asked::Wrote(path, text), false) | (Asked::Appended(path, text), true) => {
                        Some((path.clone(), text.clone()))
                    }
                    _ => None,
                })
                .collect()
        };
        let [written, appended] = [false, true].map(filed);
        let Some(answer) = ended else { return Some(format!("{:?}: unanswered after {asked:?}", self.arguments)) };
        let out = AsRef::<Shown>::as_ref(&answer).to_string();
        let err = AsRef::<str>::as_ref(AsRef::<Complaint>::as_ref(&answer)).to_owned();
        let kept = |expected: &BTreeMap<PathBuf, String>, seen: &BTreeMap<PathBuf, String>| {
            expected.iter().all(|(path, text)| seen.get(path) == Some(text))
        };
        let held = answer.code() == ExitCode::from(self.code)
            && out.get(..self.out.len()) == Some(self.out.as_str())
            && err.get(..self.err.len()) == Some(self.err.as_str())
            && kept(&self.written, &written)
            && kept(&self.appended, &appended);
        (!held).then(|| format!("{:?}: exit {:?}\n{out}{err}{written:?}{appended:?}", self.arguments, answer.code()))
    }
}
