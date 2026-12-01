use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::{fs, thread};

use console_ports::Shown;
use newtype::{Deserialize, Newtype};
use serde::Deserialize as Deserialized;
use tempfile::TempDir;
use test_failure::{Failed, Passed};

use ports::{Directory, Word};

const CASES: &str = "tests/cases.toml";

#[derive(Debug, Deserialized)]
struct Fixture {
    case: Vec<Case>,
}

#[derive(Debug, Deserialized)]
struct Case {
    arguments: Vec<Word>,
    #[serde(default)]
    files: BTreeMap<Named, Contents>,
    code: Code,
    #[serde(default)]
    out: Contents,
    #[serde(default)]
    err: Contents,
    #[serde(default)]
    written: BTreeMap<Named, Contents>,
}

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(PathBuf);

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
struct Contents(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Code(i32);

#[derive(Debug)]
struct Drift<'case> {
    case: &'case Case,
    code: Option<Code>,
    out: Shown,
    err: Shown,
    written: BTreeMap<Named, Contents>,
}

mod ports {
    use std::io;
    use std::path::PathBuf;
    use std::process::{Command, Output};

    use newtype::{Deserialize, Newtype};

    #[derive(Debug)]
    pub(crate) struct Binary;

    #[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Word(String);

    #[derive(Newtype, Clone, Debug)]
    pub(crate) struct Directory(PathBuf);

    impl Binary {
        pub(crate) fn ran(directory: &Directory, arguments: &[Word]) -> io::Result<Output> {
            let spoken = arguments.iter().map(|word| &word.0);
            Command::new(env!("CARGO_BIN_EXE_ci")).args(spoken).current_dir(&directory.0).output()
        }
    }
}

#[test]
fn every_case_exits_prints_and_writes_as_expected() -> Result<ExitCode, Failed> {
    let cases: Fixture = test_failure::cases!(CASES)?;
    let (sender, receiver) = mpsc::channel();
    thread::scope(|scope| {
        cases.case.iter().for_each(|case| {
            let reporting = sender.clone();
            scope.spawn(move || reporting.send(case.drifted().map(|drift| drift.map(Shown::said))));
        });
    });
    let drifted: Vec<Option<Shown>> = receiver.try_iter().collect::<Result<_, Failed>>()?;
    Passed::equal(&drifted.into_iter().flatten().collect::<Vec<Shown>>(), &Vec::new())
}

impl Case {
    fn drifted(&self) -> Result<Option<Drift<'_>>, Failed> {
        let directory = TempDir::new()?;
        let root = directory.path();
        let place = Directory::new(root.to_path_buf());
        self.files.iter().try_for_each(|(path, text)| fs::write(root.join(&path.0), &text.0))?;
        let ran = ports::Binary::ran(&place, &self.arguments)?;
        let [printed, complained] = [ran.stdout, ran.stderr].map(String::from_utf8);
        let [out, err] = [Shown::said(printed?), Shown::said(complained?)];
        let written: BTreeMap<Named, Contents> = self
            .written
            .keys()
            .map(|path| Ok((path.clone(), Contents(fs::read_to_string(root.join(&path.0))?))))
            .collect::<Result<_, Failed>>()?;
        let code = ran.status.code().map(Code);
        let [shown_out, shown_err]: [&str; 2] = [out.as_ref(), err.as_ref()];
        let held = code == Some(self.code)
            && shown_out.get(..self.out.0.len()) == Some(self.out.0.as_str())
            && shown_err.get(..self.err.0.len()) == Some(self.err.0.as_str())
            && written == self.written;
        Ok((!held).then_some(Drift { case: self, code, out, err, written }))
    }
}

impl fmt::Display for Drift<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Drift { case, code, out, err, written } = self;
        write!(formatter, "{:?}: exit {:?}\n{out}{err}{written:?}", case.arguments, code)
    }
}
