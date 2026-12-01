use std::fmt;
use std::path::Path;
use std::process::ExitCode;

use design::{Lint, Root, Verdict};
use file_ports::{Disk, Files};
use test_failure::{Failed, Passed};

const FIXTURES: &str = "tests/.fixtures";
const GOLDENS: &str = "tests/goldens";
const WORKSPACE: &str = "../..";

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
        test_failure::golden!(format!("{GOLDENS}/{name}.txt")).checked(Linted::of(fixture)?)
    }))
}

#[test]
fn the_workspace_the_lint_lives_in_passes_it() -> Result<ExitCode, Failed> {
    let linted = Linted::of(&Path::new(env!("CARGO_MANIFEST_DIR")).join(WORKSPACE))?;
    Passed::equal(&(linted.verdict, linted.err.as_str()), &(Verdict::Clean, ""))
}

impl Linted {
    fn of(fixture: &Path) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let verdict = Lint::from_args(&[]).verdict(&Disk, &Root::new(fixture.to_path_buf()), &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl fmt::Display for Linted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
