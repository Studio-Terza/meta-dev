use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use console_ports::Argument;
use file_ports::{Location, Naming, Text};
use lint::{Holding, Lint, Root, Verdict};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const FAMILIES: &str = "--families";
const PIPELINES: &str = "pipelines";

#[derive(Embedded)]
#[embedded(".fixtures")]
struct Fixtures;

#[derive(Embedded)]
#[embedded("goldens")]
struct Goldens;

#[derive(Debug)]
struct Linted {
    verdict: Verdict,
    out: String,
    err: String,
}

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let texts: BTreeMap<Location, Text> = fixtures.held().map(|held| (held.path, held.text)).collect();
    let holding = Holding::from(texts);
    Passed::all(fixtures.folders(&Location::from(FIXTURES)).iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).map_or_default(|named| named.to_string_lossy().into_owned());
        goldens
            .golden(&Location::from(format!("{GOLDENS}/{name}.txt")))
            .checked(Linted::of(&holding, fixture, SMELLS)?.shown())
    }))
}

#[test]
fn the_sealed_half_of_the_smells_prints_only_when_asked_by_name() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let texts: BTreeMap<Location, Text> = fixtures.held().map(|held| (held.path, held.text)).collect();
    let holding = Holding::from(texts);
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(SMELLED), SEALED)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SMELLED}_sealed.txt"))).checked(linted.shown())
}

#[test]
fn the_pipelines_fixture_reports_its_golden_families() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let texts: BTreeMap<Location, Text> = fixtures.held().map(|held| (held.path, held.text)).collect();
    let holding = Holding::from(texts);
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(PIPELINES), FAMILIES)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{PIPELINES}_families.txt"))).checked(linted.shown())
}

impl Linted {
    fn of(holding: &Holding, fixture: &Location, flag: &str) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let arguments = [Argument::new(OsString::from(flag))];
        let verdict = Lint::from_args(&arguments).verdict(holding, &Root::new(fixture.clone()), &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl Linted {
    fn shown(&self) -> String {
        format!("{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
