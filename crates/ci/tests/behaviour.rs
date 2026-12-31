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
    heard: Vec<Turn>,
    code: Code,
    #[serde(default)]
    out: Shown,
    #[serde(default)]
    err: Shown,
    #[serde(default)]
    written: BTreeMap<Location, Shown>,
    #[serde(default)]
    appended: BTreeMap<Location, Shown>,
    #[serde(default)]
    ran: Vec<Vec<Word>>,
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
    let ran = ports::Binary::ran(&[Word::new(String::from("unknown"))])?;
    let err = String::from_utf8(ran.stderr)?;
    let usage = "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n";
    Passed::equal(&(ran.status.code(), err.get(..usage.len())), &(Some(1), Some(usage)))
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

impl Turn {
    fn flat(&self) -> Vec<Answered> {
        match self {
            Turn::Many { all } => all.clone(),
            Turn::One(answered) => vec![answered.clone()],
        }
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Result<Option<Shown>, Failed> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.to_string()))).collect();
        let recordings = Recordings::new(self.heard.iter().flat_map(Turn::flat).collect());
        let answer = Cli::from_args(&arguments).recorded(start, &recordings);
        let told = recordings.told().to_string();
        let [mut shown, mut complained] = [Vec::new(), Vec::new()];
        let code = answer.written(&mut shown, &mut complained);
        let (out, err) = (String::from_utf8(shown)?, String::from_utf8(complained)?);
        let kept = |verb: &str, expected: &BTreeMap<Location, Shown>| {
            expected.iter().all(|(path, text)| told.contains(&format!("{verb} {}:\n{text}\n", path.display())))
        };
        let said = |words: &Vec<Word>| words.iter().map(|word| format!("{word} ")).collect::<Vec<_>>().concat();
        let [begun, warned] = [&self.out, &self.err].map(Shown::to_string);
        let held = code == ExitCode::from(self.code.0)
            && out.get(..begun.len()) == Some(begun.as_str())
            && err.get(..warned.len()) == Some(warned.as_str())
            && kept("write", &self.written)
            && kept("append", &self.appended)
            && self.ran.iter().map(said).all(|spoken| told.contains(&format!(" {spoken}in ")));
        let drift = || Shown::said(format_args!("{:?}: exit {code:?}\n{out}{err}{told}", self.arguments));
        Ok((!held).then(drift))
    }
}
