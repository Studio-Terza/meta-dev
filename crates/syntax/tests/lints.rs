use std::fmt;
use std::path::Path;
use std::process::ExitCode;

use design::{Lint, Verdict};
use file_ports::{Files, Memory};
use test_failure::{Failed, Fixture, Golden, Passed};

const FIXTURES: &str = "tests/.fixtures";
const GOLDENS: &str = "tests/goldens";

#[derive(Debug)]
struct Linted {
    verdict: Verdict,
    out: String,
    err: String,
}

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = Fixture::tree(&manifest.join(FIXTURES))?;
    Passed::all(fixtures.entries(&manifest.join(FIXTURES))?.iter().map(|fixture| {
        let name = fixture.file_name().map_or_default(|named| named.to_string_lossy().into_owned());
        Golden::at(manifest, &format!("{GOLDENS}/{name}.txt")).checked(&Linted::of(&fixtures, fixture)?.to_string())
    }))
}

impl Linted {
    fn of(fixtures: &Memory, fixture: &Path) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let verdict = Lint::from_args([]).verdict(fixtures, fixture, &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl fmt::Display for Linted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
