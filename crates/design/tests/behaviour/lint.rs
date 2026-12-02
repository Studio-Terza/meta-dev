use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use design::{Lint, Verdict};
use file_ports::Memory;
use test_failure::{Failed, Fixture, Golden, Passed};

const RUNS: [&[&str]; 3] =
    [&["workspace"], &["/nowhere", "bad_manifest/notes"], &["workspace/app", "workspace/store-ports"]];

#[derive(Debug)]
struct Fixtures {
    root: PathBuf,
    tree: Memory,
}

#[derive(Debug)]
struct Ran {
    verdict: Verdict,
    out: String,
    err: String,
}

#[derive(Debug)]
struct Unwritable;

#[test]
fn every_lint_run_reads_the_disk_as_its_arguments_say_and_ends_in_its_verdict() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("tests/.lint");
    let fixtures = Fixtures { tree: Fixture::tree(&root)?, root };
    let shown = RUNS.iter().map(|arguments| Ok(fixtures.ran(arguments)?.shown(arguments)));
    let golden = Golden::at(manifest, "tests/behaviour/runs.txt").checked(&shown.collect::<Result<String, Failed>>()?);
    let [timed, failed] =
        [fixtures.ran(&["--timings", "workspace/store-ports"])?.out, fixtures.ran(&["--timings", "/nowhere"])?.out];
    let mut err = Vec::new();
    let clean = fixtures.root.join("clean");
    let unwritten = Lint::from_args([]).verdict(&fixtures.tree, &clean, &mut Unwritable, &mut err);
    Passed::all([
        golden,
        Passed::when(timed.contains("run:") && !timed.contains(" 0  run:") && failed.contains("find:")),
        Passed::equal(
            &(unwritten, String::from_utf8(err)?),
            &(Verdict::Refused, "cannot write the output: refused\n".to_owned()),
        ),
    ])
}

impl Fixtures {
    fn ran(&self, arguments: &[&str]) -> Result<Ran, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let asked = ["lint"].iter().chain(arguments).map(OsString::from).collect::<Vec<OsString>>();
        let lint = Lint::asked(&asked).ok_or("a lint run is asked for by name")?;
        let verdict = lint.verdict(&self.tree, &self.root, &mut out, &mut err);
        Ok(Ran { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl Ran {
    fn shown(&self, arguments: &[&str]) -> String {
        format!("$ design lint {}\n{:?}\n--- out\n{}--- err\n{}", arguments.join(" "), self.verdict, self.out, self.err)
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
