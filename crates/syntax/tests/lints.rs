use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use console_ports::Argument;
use file_ports::{Bytes, Location, Naming};
use lint::{Holding, Lint, Root, Verdict};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const FAMILIES: &str = "--families";
const PIPELINES: &str = "pipelines";
const MANIFEST: &str = "Cargo.toml";
const SMELLS_FILE: &str = "smells.toml";
const UNREADABLE: [u8; 2] = [0xff, 0xfe];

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

#[derive(Debug)]
struct Run {
    root: Location,
    unread: Location,
    shown: Location,
}

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let holding = Holding::from(fixtures.files().clone());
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
    let holding = Holding::from(fixtures.files().clone());
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(SMELLED), SEALED)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SMELLED}_sealed.txt"))).checked(linted.shown())
}

#[test]
fn the_pipelines_fixture_reports_its_golden_families() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let holding = Holding::from(fixtures.files().clone());
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(PIPELINES), FAMILIES)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{PIPELINES}_families.txt"))).checked(linted.shown())
}

#[test]
fn a_file_the_lint_cannot_read_refuses_the_run_instead_of_reading_as_absent() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let unreadable = |path: &Location| {
        let held = fixtures.files().iter().map(|(at, text)| (at.clone(), Bytes::from(text.read())));
        let bytes: BTreeMap<Location, Bytes> = held.chain([(path.clone(), Bytes::new(UNREADABLE.to_vec()))]).collect();
        Holding::from(bytes)
    };
    let workspace = Location::from(FIXTURES).join(PIPELINES);
    let smelled = Location::from(FIXTURES).join(SMELLED);
    let runs = [
        Run { root: workspace.join("alpha"), unread: workspace.join(MANIFEST), shown: workspace.join(MANIFEST) },
        Run { root: smelled.clone(), unread: smelled.join(SMELLS_FILE), shown: Location::from(SMELLS_FILE) },
    ];
    let refused = runs
        .iter()
        .map(|run| {
            let linted = Linted::of(&unreadable(&run.unread), &run.root, SMELLS)?;
            Ok((linted.verdict, linted.err))
        })
        .collect::<Result<Vec<(Verdict, String)>, Failed>>()?;
    let told = |run: &Run| (Verdict::Refused, format!("cannot read {}: invalid data\n", run.shown.display()));
    Passed::equal(&refused, &runs.iter().map(told).collect::<Vec<(Verdict, String)>>())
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
