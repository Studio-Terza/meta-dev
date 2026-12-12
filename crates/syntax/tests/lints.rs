use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use console_ports::Argument;
use file_ports::{Bytes, Location, Naming};
use lint::{Holding, Lint, Root, Verdict};
use syntax::{Gold, Half, Judged, Scored, Shown};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const FAMILIES: &str = "--families";
const PIPELINES: &str = "pipelines";
const QUERIES: &str = "store_queries";
const BROKEN: &str = "broken";
const MANIFEST: &str = "Cargo.toml";
const SMELLS_FILE: &str = "smells.toml";
const UNREADABLE: [u8; 2] = [0xff, 0xfe];
const HERE: &str = ".";
const UNFOUND: &str = "nowhere";
const FLOW: &str = "flow";
const GOLD: &str = r#"
[[family]]
pull = 1
half = "test"
before = "before"
after = "after"
name = "two readers of one path"
owner = ["00000000"]
members = [{ path = "alpha/src/lib.rs", line = 43 }, { path = "alpha/src/lib.rs", line = 77 }]

[[family]]
pull = 2
half = "tune"
before = "tuned"
after = "turned"
name = "a family of one member, under the least a family holds"
owner = ["f0000000"]
members = [{ path = "alpha/src/lib.rs", line = 15 }]
"#;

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
        (workspace.join("alpha"), workspace.join(MANIFEST), workspace.join(MANIFEST)),
        (smelled.clone(), smelled.join(SMELLS_FILE), Location::from(SMELLS_FILE)),
    ];
    let read = runs
        .iter()
        .map(|(root, unread, shown)| {
            let linted = Linted::of(&unreadable(unread), root, SMELLS)?;
            Ok((linted.verdict, linted.err, format!("cannot read {}: invalid data\n", shown.display())))
        })
        .collect::<Result<Vec<(Verdict, String, String)>, Failed>>()?;
    let told: Vec<(Verdict, String)> = read.iter().map(|(verdict, _err, shown)| (*verdict, shown.clone())).collect();
    let shown: Vec<(Verdict, String)> = read.iter().map(|(verdict, err, _told)| (*verdict, err.clone())).collect();
    Passed::all([Passed::equal(&shown, &told), Passed::equal(&shown.len(), &runs.len())])
}

#[test]
fn a_root_named_as_itself_shows_each_path_it_holds_below_that_name() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let holding = Holding::from(fixtures.files().clone());
    let root = Location::from(FIXTURES).join(BROKEN);
    let named = [Argument::new(OsString::from(SMELLS)), Argument::new(OsString::from(root.as_os_str()))];
    let mut err = Vec::new();
    let verdict = Lint::from_args(&named).verdict(&holding, &Root::new(Location::default()), &mut Vec::new(), &mut err);
    let told = String::from_utf8(err)?;
    let here = Linted::of(&holding, &root, SMELLS)?;
    Passed::all([
        Passed::equal(&told.contains(".fixtures/broken/src/bad.rs:1"), &true),
        Passed::equal(&here.err.contains("src/bad.rs:1"), &true),
        Passed::equal(&(verdict, here.verdict), &(Verdict::Refused, Verdict::Refused)),
    ])
}

#[test]
fn every_store_query_a_statement_names_is_read_from_the_tree() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let holding = Holding::from(fixtures.files().clone());
    let here = [Location::from(HERE)];
    let judged = Judged::read(&holding, &Location::from(FIXTURES).join(QUERIES), &here, Shown::Gate);
    let queries: Vec<&str> = judged.queries().iter().map(String::as_str).collect();
    Passed::equal(
        &queries,
        &vec!["SELECT count(*) AS counted FROM messages", "SELECT said FROM messages WHERE uuid = ?1"],
    )
}

#[test]
fn a_timed_run_writes_what_each_stage_of_its_reading_spent() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let holding = Holding::from(fixtures.files().clone());
    let here = [Location::from(HERE)];
    let judged = Judged::read(&holding, &Location::from(FIXTURES).join(QUERIES), &here, Shown::Timings);
    let mut out = Vec::new();
    let verdict = judged.written(Shown::Timings, &mut out, &mut Vec::new())?;
    let told = String::from_utf8(out)?;
    let nowhere = Judged::read(&holding, &Location::from(FIXTURES), &[Location::from(UNFOUND)], Shown::Timings);
    let mut missed = Vec::new();
    let refused = nowhere.written(Shown::Timings, &mut missed, &mut Vec::new())?;
    let unfound = String::from_utf8(missed)?;
    Passed::all([
        Passed::equal(&told.matches("\"stage\":\"run\"").count(), &1),
        Passed::equal(&told.contains("\"said\":\"parse each file once\""), &true),
        Passed::equal(&told.contains("\"said\":\"join what every file claimed into one reading\""), &true),
        Passed::equal(&verdict, &Verdict::Violations),
        Passed::equal(&unfound.contains("\"stage\":\"find\""), &true),
        Passed::equal(&refused, &Verdict::Refused),
    ])
}

#[test]
fn a_verdict_is_the_exit_code_a_run_ends_in() -> Result<ExitCode, Failed> {
    let coded = |verdict: Verdict| format!("{:?}", ExitCode::from(verdict));
    Passed::all([
        Passed::equal(&coded(Verdict::Clean), &format!("{:?}", ExitCode::SUCCESS)),
        Passed::equal(&coded(Verdict::Violations), &format!("{:?}", ExitCode::FAILURE)),
        Passed::equal(&coded(Verdict::Refused), &format!("{:?}", ExitCode::FAILURE)),
    ])
}

#[test]
fn a_gold_names_the_commits_of_its_half_and_scores_each_family_it_holds_against_what_was_flagged()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let holding = Holding::from(fixtures.files().clone());
    let at = Location::from(FIXTURES).join(PIPELINES);
    let here = [Location::from(HERE)];
    let flagged = |root: &Location| Judged::read(&holding, root, &here, Shown::Families).families();
    let other = Location::from(FIXTURES).join(FLOW);
    let held = BTreeMap::from([("before", flagged(&at)), ("after", flagged(&at))]);
    let alone = BTreeMap::from([("before", flagged(&at))]);
    let shaped = BTreeMap::from([("before", flagged(&at)), ("after", flagged(&other))]);
    let gold = Gold::read(GOLD).map_err(|untyped| Failed::from(untyped.to_string()))?;
    let commits: Vec<&str> = gold.commits(Half::Test).into_iter().collect();
    let tune: Vec<&str> = gold.commits(Half::Tune).into_iter().collect();
    let kept = format!("{:?}", Scored::tally(&gold.scored(Half::Test, &held)));
    let gone = format!("{:?}", Scored::tally(&gold.scored(Half::Test, &alone)));
    let reshaped = format!("{:?}", Scored::tally(&gold.scored(Half::Test, &shaped)));
    let missed = format!("{:?}", Scored::tally(&gold.scored(Half::Tune, &held)));
    Passed::all([
        Passed::equal(&commits, &vec!["after", "before"]),
        Passed::equal(&tune, &vec!["tuned", "turned"]),
        Passed::equal(&kept.contains("families: Count(1), found: Count(1), gone: Count(0)"), &true),
        Passed::equal(&gone.contains("families: Count(1), found: Count(1), gone: Count(1)"), &true),
        Passed::equal(&reshaped.contains("families: Count(1), found: Count(1), gone: Count(1)"), &true),
        Passed::equal(&missed.contains("families: Count(1), found: Count(0), gone: Count(0)"), &true),
    ])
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
