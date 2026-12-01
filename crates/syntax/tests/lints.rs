use std::ffi::OsString;
use std::fmt;
use std::path::Path;
use std::process::ExitCode;

use design::{Lint, Verdict};
use file_ports::{Disk, Files};
use test_failure::{Failed, Golden, Passed};

const FIXTURES: &str = "tests/.fixtures";
const GOLDENS: &str = "tests/goldens";
const WORKSPACE: &str = "../..";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";

#[derive(Debug)]
struct Linted {
    verdict: Verdict,
    out: String,
    err: String,
}

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    Passed::all(Disk.entries(&manifest.join(FIXTURES))?.iter().map(|fixture| {
        let name = fixture.file_name().map_or_default(|named| named.to_string_lossy().into_owned());
        let linted = Linted::of(fixture, [OsString::from(SMELLS)])?;
        Golden::at(manifest, &format!("{GOLDENS}/{name}.txt")).checked(&linted.to_string())
    }))
}

#[test]
fn the_sealed_half_of_the_smells_prints_only_when_asked_by_name() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let linted = Linted::of(&manifest.join(FIXTURES).join(SMELLED), [OsString::from(SEALED)])?;
    Golden::at(manifest, &format!("{GOLDENS}/{SMELLED}_sealed.txt")).checked(&linted.to_string())
}

#[test]
fn the_workspace_the_lint_lives_in_passes_it() -> Result<ExitCode, Failed> {
    let linted = Linted::of(&Path::new(env!("CARGO_MANIFEST_DIR")).join(WORKSPACE), [])?;
    Passed::equal(&(linted.verdict, linted.err.as_str()), &(Verdict::Clean, ""))
}

impl Linted {
    fn of(fixture: &Path, arguments: impl IntoIterator<Item = OsString>) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let verdict = Lint::from_args(arguments).verdict(&Disk, fixture, &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl fmt::Display for Linted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
