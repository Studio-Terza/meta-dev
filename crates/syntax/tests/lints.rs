use std::ffi::OsString;
use std::fmt;
use std::process::ExitCode;

use console_ports::Argument;
use design::{Lint, Root, Verdict};
use file_ports::{Disk, Files, Location, Naming};
use test_failure::{Failed, Passed};

const FIXTURES: &str = "tests/.fixtures";
const GOLDENS: &str = "tests/goldens";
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
    let manifest = Location::from(env!("CARGO_MANIFEST_DIR"));
    Passed::all(Disk.entries(&manifest.join(FIXTURES))?.iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).map_or_default(|named| named.to_string_lossy().into_owned());
        test_failure::golden!(format!("{GOLDENS}/{name}.txt")).checked(Linted::of(fixture, SMELLS)?)
    }))
}

#[test]
fn the_sealed_half_of_the_smells_prints_only_when_asked_by_name() -> Result<ExitCode, Failed> {
    let manifest = Location::from(env!("CARGO_MANIFEST_DIR"));
    let linted = Linted::of(&manifest.join(FIXTURES).join(SMELLED), SEALED)?;
    test_failure::golden!(format!("{GOLDENS}/{SMELLED}_sealed.txt")).checked(linted)
}

impl Linted {
    fn of(fixture: &Location, flag: &str) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let arguments = [Argument::new(OsString::from(flag))];
        let verdict = Lint::from_args(&arguments).verdict(&Disk, &Root::new(fixture.clone()), &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl fmt::Display for Linted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
