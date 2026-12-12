use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use console_ports::Argument;
use file_ports::{Location, Naming};
use json_ports::Json;
use lint::{Lint, Root};
use syntax::{Families, Gold, Half, Holding, Judged, Scored, Shown, Verdict};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const FAMILIES: &str = "--families";
const PIPELINES: &str = "pipelines";
const GOLD: &str = ".scoring/gold.toml";
const CHECKOUTS: &str = ".scoring/checkouts";
const SCORED: &str = "scoring";
const HERE: &str = ".";

#[derive(Embedded)]
#[embedded(".fixtures")]
struct Fixtures;

#[derive(Embedded)]
#[embedded("goldens")]
struct Goldens;

#[derive(Embedded)]
#[embedded(".scoring")]
struct Scoring;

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
fn every_half_of_a_gold_is_scored_against_the_families_of_the_checkouts_it_names() -> Result<ExitCode, Failed> {
    let scoring = Scoring::tree();
    let goldens = Goldens::tree();
    let holding = Holding::from(scoring.files().clone());
    let read = scoring.files().get(&Location::from(GOLD)).ok_or("the gold is embedded beside its checkouts")?;
    let gold = Gold::read(read.read())?;
    let shown = [Half::Tune, Half::Test].into_iter().map(|half| Scoring::said(&gold, half, &holding));
    let said = shown.collect::<Result<String, Failed>>()?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SCORED}.txt"))).checked(said)
}

impl Scoring {
    fn said(gold: &Gold, half: Half, holding: &Holding) -> Result<String, Failed> {
        let roots = [Location::from(HERE)];
        let flagged: BTreeMap<&str, Families> = gold
            .commits(half)
            .into_iter()
            .map(|commit| {
                let working = Location::from(CHECKOUTS).join(commit);
                (commit, Judged::read(holding, &working, &roots, Shown::Families).families())
            })
            .collect();
        let scored = gold.scored(half, &flagged);
        let tally = Scored::tally(&scored);
        let written = scored.iter().map(|each| Json::Compact.written(each)).chain([Json::Compact.written(&tally)]);
        let lines = written.map(|line| Ok(format!("{}\n", line?))).collect::<Result<String, Failed>>()?;
        Ok(format!("--- {half}\n{lines}"))
    }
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
