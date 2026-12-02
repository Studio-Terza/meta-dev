use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use console_ports::Argument;
use design::{Lint, Root, Verdict};
use file_ports::{Disk, Location};
use test_failure::{Failed, Passed};

use super::words::{Spot, Text};

const RUNS: [&[&str]; 4] =
    [&["workspace"], &["nowhere", "bad_manifest/notes"], &["workspace/app", "workspace/store-ports"], &["queries"]];

#[derive(Debug)]
struct Fixtures(Spot);

#[derive(Debug)]
struct Ran {
    verdict: Verdict,
    out: Text,
    err: Text,
}

#[derive(Debug)]
struct Unwritable;

#[test]
fn every_lint_run_reads_the_disk_as_its_arguments_say_and_ends_in_its_verdict() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/.lint")));
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let shown = RUNS.iter().map(|arguments| {
        let spoken = words(arguments);
        Ok(fixtures.ran(&spoken)?.shown(&spoken).0)
    });
    let golden = test_failure::golden!("tests/behaviour/runs.txt").checked(shown.collect::<Result<String, Failed>>()?);
    let timing = fixtures.ran(&words(&["--timings", "workspace/store-ports"]))?;
    let untimed = fixtures.ran(&words(&["workspace/store-ports"]))?;
    let [timed, failed] = [timing.out, fixtures.ran(&words(&["--timings", "nowhere"]))?.out];
    let mut err = Vec::new();
    let clean = fixtures.0.0.join("clean");
    let unwritten = Lint::from_args(&[]).verdict(&Disk, &Root::new(Location::from(clean)), &mut Unwritable, &mut err);
    Passed::all([
        golden,
        Passed::equal(
            &[timed.0.contains("run:"), timed.0.contains(" 0  run:"), failed.0.contains("find:")],
            &[true, false, true],
        ),
        Passed::equal(&(timing.verdict, timing.err), &(untimed.verdict, untimed.err)),
        Passed::equal(
            &(unwritten, String::from_utf8(err)?),
            &(Verdict::Refused, "cannot write the output: refused\n".to_owned()),
        ),
    ])
}

impl Fixtures {
    fn ran(&self, arguments: &[Text]) -> Result<Ran, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let asked: Vec<Argument> = ["lint"]
            .into_iter()
            .chain(arguments.iter().map(|word| word.0.as_str()))
            .map(|word| Argument::new(OsString::from(word)))
            .collect();
        let lint = Lint::asked(&asked).ok_or("a lint run is asked for by name")?;
        let verdict = lint.verdict(&Disk, &Root::new(Location::from(self.0.0.clone())), &mut out, &mut err);
        Ok(Ran { verdict, out: Text(String::from_utf8(out)?), err: Text(String::from_utf8(err)?) })
    }
}

impl Ran {
    fn shown(&self, arguments: &[Text]) -> Text {
        let spoken: Vec<&str> = arguments.iter().map(|word| word.0.as_str()).collect();
        Text(format!(
            "$ design lint {}\n{:?}\n--- out\n{}--- err\n{}",
            spoken.join(" "),
            self.verdict,
            self.out,
            self.err
        ))
    }
}

impl Write for Unwritable {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("refused"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
