use std::collections::BTreeMap;
use std::process::ExitCode;

use ci::Cli;
use console_ports::{Argument, Shown};
use dispatch_ports::Call;
use failure_derive::Embedded;
use file_ports::Location;
use machine::{Answered, Asked, Played};
use newtype_derive::{Deserialize, Newtype};
use test_failure::{Embedded, Failed, Passed};
use timer_ports::Wall;

use ports::Word;

#[derive(Embedded)]
#[embedded("cases.toml")]
struct Goldens;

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
    let cases: Fixture = Goldens::tree().cases(&Location::from("cases.toml"))?;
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
    use std::ffi::OsString;
    use std::io;
    use std::process::{Command, Output};

    use console_ports::Argument;
    use newtype_derive::{Deserialize, Newtype};

    #[derive(Debug)]
    pub(crate) struct Binary;

    #[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Word(String);

    impl Word {
        pub(crate) fn argument(&self) -> Argument {
            Argument::new(OsString::from(self.0.clone()))
        }
    }

    impl Binary {
        pub(crate) fn ran(arguments: &[Word]) -> io::Result<Output> {
            Command::new(env!("CARGO_BIN_EXE_ci")).args(arguments.iter().map(|word| &word.0)).output()
        }
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Option<Shown> {
        let arguments: Vec<Argument> = self.arguments.iter().map(Word::argument).collect();
        let Played { asked, ended } = Cli::from_args(&arguments).recorded(start, &self.heard);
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
                        Some((path.at(Named), Contents(text.read().to_owned())))
                    }
                    _ => None,
                })
                .collect()
        };
        let [written, appended] = [Filing::Written, Filing::Appended].map(filed);
        let ran: Vec<Spoken> = asked.iter().flat_map(Case::calls).collect();
        let Some(answer) = ended else {
            return Some(Shown::said(format!("{:?}: unanswered after {asked:?}", self.arguments)));
        };
        let (out, err, code) =
            answer.made(|shown, complaint, code| (shown.read().to_owned(), complaint.read().to_owned(), code));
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
        Spoken::new(vec![Word::new(call.shown(Location::clone).to_string())])
    }
}
