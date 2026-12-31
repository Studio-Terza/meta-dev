use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use ci::Cli;
use console_ports::{Argument, Shown};
use file_ports::Location;
use machine::{Answered, Recordings};
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype};
use test_failure::{Failed, Passed};
use timer_ports::Wall;

use ports::Word;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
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
}

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(Location);

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
struct Contents(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Code(u8);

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
    let ran = ports::Binary::ran(&[Word::new(String::from("report.json"))])?;
    let err = Contents(String::from_utf8(ran.stderr)?);
    let usage = Contents(String::from("usage: ci <report> <shard>...\n"));
    Passed::equal(&(ran.status.code(), err), &(Some(1), usage))
}

mod ports {
    use std::io;
    use std::process::{Command, Output};

    use newtype_derive::{Deserialize, Display, Newtype};

    #[derive(Debug)]
    pub(crate) struct Binary;

    #[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Word(String);

    impl Binary {
        pub(crate) fn ran(arguments: &[Word]) -> io::Result<Output> {
            Command::new(env!("CARGO_BIN_EXE_ci")).args(arguments.iter().map(|word| &word.0)).output()
        }
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Result<Option<Shown>, Failed> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.to_string()))).collect();
        let recordings = Recordings::new(self.heard.clone());
        let answer = Cli::from_args(&arguments).recorded(start, &recordings);
        let told = recordings.told().to_string();
        let [mut shown, mut complained] = [Vec::new(), Vec::new()];
        let code = answer.written(&mut shown, &mut complained);
        let (out, err) = (String::from_utf8(shown)?, String::from_utf8(complained)?);
        let wrote = |(path, text): (&Named, &Contents)| format!("write {}:\n{}\n", path.0.display(), text.0);
        let held = code == ExitCode::from(self.code.0)
            && out.get(..self.out.0.len()) == Some(self.out.0.as_str())
            && err.get(..self.err.0.len()) == Some(self.err.0.as_str())
            && self.written.iter().map(wrote).all(|filed| told.contains(&filed));
        let drift = || Shown::said(format_args!("{:?}: exit {code:?}\n{out}{err}{told}", self.arguments));
        Ok((!held).then(drift))
    }
}
