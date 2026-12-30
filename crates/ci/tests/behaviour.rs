use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use ci::Cli;
use console_ports::{Argument, Shown};
use dispatch_ports::{Call, Ran};
use file_ports::{Bytes, Kind, Location, Size, Text};
use machine::{Answered, Answerer, Exhausted, Recordings, Refusal, Statement, Tailed, Written};
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype};
use pipeline::Measure;
use store_ports::Value;
use test_failure::{Failed, Passed};
use timer_ports::{Pause, Timeout, Wall};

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
struct Recorder {
    heard: Recordings,
    ran: RefCell<Vec<Spoken>>,
    written: RefCell<BTreeMap<Named, Option<Contents>>>,
    appended: RefCell<BTreeMap<Named, Option<Contents>>>,
}

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Spoken(Vec<Word>);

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
    let ran = ports::Binary::ran(&[Word::new(String::from("unknown"))])?;
    let err = Contents(String::from_utf8(ran.stderr)?);
    let usage = "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n";
    Passed::equal(&(ran.status.code(), err.0.get(..usage.len())), &(Some(1), Some(usage)))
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

impl Recorder {
    fn of(heard: &[Turn]) -> Recorder {
        Recorder {
            heard: Recordings::new(heard.iter().flat_map(Turn::flat).collect()),
            ran: RefCell::default(),
            written: RefCell::default(),
            appended: RefCell::default(),
        }
    }
}

impl Answerer for Recorder {
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted> {
        self.ran.borrow_mut().joining(calls.iter().map(Spoken::said).collect());
        self.heard.ran(calls, now)
    }

    fn paused(&self, pause: Pause, now: Wall) -> Result<Wall, Exhausted> {
        self.heard.paused(pause, now)
    }

    fn said(&self, line: &Shown, now: Wall) -> Result<Wall, Exhausted> {
        self.heard.said(line, now)
    }

    fn read(&self, file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.heard.read(file)
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.heard.read_from(file, from)
    }

    fn tailed(&self, file: &Location, length: Size, bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted> {
        self.heard.tailed(file, length, bound)
    }

    fn kind(&self, file: &Location) -> Result<Kind, Exhausted> {
        self.heard.kind(file)
    }

    fn listed(&self, directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted> {
        self.heard.listed(directory)
    }

    fn made(&self, directory: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard.made(directory)
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.written.borrow_mut().joining(BTreeMap::from([(Named(file.clone()), Some(Contents(text.to_string())))]));
        self.heard.wrote(file, text)
    }

    fn appended(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.appended.borrow_mut().joining(BTreeMap::from([(Named(file.clone()), Some(Contents(text.to_string())))]));
        self.heard.appended(file, text)
    }

    fn locked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard.locked(file)
    }

    fn unlocked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard.unlocked(file)
    }

    fn fetched(&self, statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted> {
        self.heard.fetched(statement)
    }

    fn committed(&self, statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted> {
        self.heard.committed(statements)
    }
}

impl Case {
    fn drifted(&self, start: Wall) -> Result<Option<Shown>, Failed> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.to_string()))).collect();
        let recorder = Recorder::of(&self.heard);
        let answer = Cli::from_args(&arguments).recorded(start, &recorder);
        let [written, appended] = [recorder.written, recorder.appended].map(RefCell::into_inner);
        let ran = recorder.ran.into_inner();
        let [mut shown, mut complained] = [Vec::new(), Vec::new()];
        let code = answer.written(&mut shown, &mut complained);
        let (out, err) = (String::from_utf8(shown)?, String::from_utf8(complained)?);
        let kept = |expected: &BTreeMap<Named, Contents>, seen: &BTreeMap<Named, Option<Contents>>| {
            expected.iter().all(|(path, text)| seen.get(path).and_then(Option::as_ref) == Some(text))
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
}

impl Spoken {
    fn said(call: &Call) -> Spoken {
        let command = call.command();
        let said = [command.get_program()].into_iter().chain(command.get_args());
        Spoken::new(said.map(|word| Word::new(word.to_string_lossy().into_owned())).collect())
    }
}
