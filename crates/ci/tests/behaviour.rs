use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;

use ci::Cli;
use dispatch_ports::{Complained, Printed, Ran, Scripted};
use file_ports::{Bytes, Files, Memory};
use serde::Deserialize;
use test_failure::{Cases, Failed, Passed};
use timer_ports::{Frozen, Wall};

const CASES: &str = "tests/cases.toml";
const BINARY: &str = "tests/binary.toml";
const SUCCEEDS: &str = "true";
const FAILS: &str = "false";

#[derive(Debug, Deserialize)]
struct Fixture {
    case: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    arguments: Vec<String>,
    #[serde(default)]
    files: BTreeMap<String, String>,
    code: u8,
    #[serde(default)]
    out: String,
    #[serde(default)]
    err: String,
    #[serde(default)]
    written: BTreeMap<String, String>,
}

#[derive(Debug)]
struct Answered {
    code: ExitCode,
    out: String,
    err: String,
    written: BTreeMap<String, String>,
}

mod ports {
    use std::io;
    use std::path::Path;
    use std::process::{Command, Output};

    #[derive(Debug)]
    pub(crate) struct Binary;

    impl Binary {
        pub(crate) fn ran(directory: &Path, arguments: &[String]) -> io::Result<Output> {
            Command::new(env!("CARGO_BIN_EXE_ci")).args(arguments).current_dir(directory).output()
        }
    }
}

#[test]
fn every_case_exits_prints_and_writes_as_expected() -> Result<ExitCode, Failed> {
    let cases: Fixture = Cases::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(CASES))?;
    let (sender, receiver) = mpsc::channel();
    thread::scope(|scope| {
        cases.case.iter().for_each(|case| {
            let reporting = sender.clone();
            scope.spawn(move || reporting.send(case.answered().map(|answered| case.drifted(&answered))));
        });
    });
    let drifted: Vec<Option<String>> = receiver.try_iter().collect::<Result<_, Failed>>()?;
    Passed::equal(&drifted.into_iter().flatten().collect::<Vec<String>>(), &Vec::new())
}

#[test]
fn the_binary_wires_the_real_disk_clock_and_shell_and_lets_the_timed_program_print_first() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases: Fixture = Cases::read(&manifest.join(BINARY))?;
    let runs = cases.case.iter().map(|case| {
        let ran = ports::Binary::ran(manifest, &case.arguments)?;
        let code = ExitCode::from(ran.status.code().map_or(Ok(u8::MAX), u8::try_from)?);
        let answered = Answered {
            code,
            out: String::from_utf8(ran.stdout)?,
            err: String::from_utf8(ran.stderr)?,
            written: BTreeMap::new(),
        };
        Ok(case.drifted(&answered))
    });
    let drifted: Vec<Option<String>> = runs.collect::<Result<_, Failed>>()?;
    Passed::equal(&drifted.into_iter().flatten().collect::<Vec<String>>(), &Vec::new())
}

impl Case {
    fn answered(&self) -> Result<Answered, Failed> {
        let files = Memory::default();
        self.files
            .iter()
            .try_for_each(|(path, text)| files.write(Path::new(path), Bytes::from(text.as_str())).map(drop))?;
        let shell: Scripted = [
            (SUCCEEDS, Ran::Succeeded(Printed::default())),
            (FAILS, Ran::Failed(Printed::default(), Complained::default())),
        ]
        .into_iter()
        .collect();
        let arguments: Vec<OsString> = self.arguments.iter().map(OsString::from).collect();
        let answer = Cli::from_args(&arguments).answer(&files, Frozen::at(Wall::now()), shell);
        let [mut out, mut err] = [Vec::new(), Vec::new()];
        let code = answer.written(&mut out, &mut err);
        let written = self
            .written
            .keys()
            .map(|path| Ok((path.clone(), files.read_text(Path::new(path))?.as_ref().to_owned())))
            .collect::<Result<_, Failed>>()?;
        Ok(Answered { code, out: String::from_utf8(out)?, err: String::from_utf8(err)?, written })
    }

    fn drifted(&self, answered: &Answered) -> Option<String> {
        let Answered { code, out, err, written } = answered;
        let held = *code == ExitCode::from(self.code)
            && out.get(..self.out.len()) == Some(self.out.as_str())
            && err.get(..self.err.len()) == Some(self.err.as_str())
            && *written == self.written;
        (!held).then(|| format!("{:?}: exit {code:?}\n{out}{err}{written:?}", self.arguments))
    }
}
