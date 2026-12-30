use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use console_ports::Argument;
use failure_derive::Embedded;
use file_ports::{Location, Naming};
use json_ports::Json;
use lint::{Gathered, Lint};
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype};
use syntax::{Holding, Judged, Shown, Verdict};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const EXCLUDED: &str = "members/libs/skipped";
const SKIPPED: &str = "members_skipped";
const FREE: &str = "no_free_fns";
const WALKED: &str = ".tree";
const GONE: &str = "src/gone.rs";
const NOWHERE: &str = "nowhere";
const FOUND: &str = "find";
const RAN: &str = "run";
const STAGES: [&str; 7] = ["claim", "find", "gather", "parse", "reduce", "run", "visit"];
const HERE: &str = ".";

#[derive(Embedded)]
#[embedded(".fixtures")]
struct Fixtures;

#[derive(Embedded)]
#[embedded("goldens")]
struct Goldens;

#[derive(Embedded)]
#[embedded(".tree")]
struct Held;

#[derive(Debug)]
struct Walked;

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Timed {
    stage: Named,
}

#[derive(Debug)]
struct Linted {
    verdict: Verdict,
    out: String,
    err: String,
}

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::files();
    let goldens = Goldens::tree();
    let folders: BTreeSet<Location> = fixtures.keys().map(|path| path.components().take(2).collect()).collect();
    let gathered = Gathered::from(fixtures);
    Passed::all(folders.iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).unwrap_or_default();
        goldens
            .golden(&Location::from(format!("{GOLDENS}/{}.txt", name.display())))
            .checked(Linted::of(&gathered, fixture, SMELLS)?.shown())
    }))
}

#[test]
fn the_sealed_half_of_the_smells_prints_only_when_asked_by_name() -> Result<ExitCode, Failed> {
    let goldens = Goldens::tree();
    let gathered = Gathered::from(Fixtures::files());
    let linted = Linted::of(&gathered, &Location::from(FIXTURES).join(SMELLED), SEALED)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SMELLED}_sealed.txt"))).checked(linted.shown())
}

#[test]
fn a_root_the_workspace_above_it_excludes_holds_no_crate_to_read() -> Result<ExitCode, Failed> {
    let goldens = Goldens::tree();
    let gathered = Gathered::from(Fixtures::files());
    let linted = Linted::of(&gathered, &Location::from(FIXTURES).join(EXCLUDED), SMELLS)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SKIPPED}.txt"))).checked(linted.shown())
}

#[test]
fn a_source_that_was_missing_is_passed_over_and_one_that_cannot_be_read_refuses_the_run() -> Result<ExitCode, Failed> {
    let root = Location::from(WALKED);
    let verdict = |kind: io::ErrorKind| {
        let read = BTreeMap::from([(root.join(GONE), Err(io::Error::from(kind).into()))]);
        Walked::verdict(&Walked::held().added(read), &root)
    };
    Passed::all([
        Passed::equal(&verdict(io::ErrorKind::NotFound)?, &Verdict::Clean),
        Passed::equal(&verdict(io::ErrorKind::InvalidData)?, &Verdict::Refused),
    ])
}

#[test]
fn a_run_reads_the_tree_at_the_root_the_reader_canonicalised_for_it() -> Result<ExitCode, Failed> {
    let given = Location::from(NOWHERE);
    let rooted = Walked::held().rooted(&given, Ok(Location::from(WALKED)));
    let unrooted = Walked::held();
    Passed::all([
        Passed::equal(&Walked::verdict(&rooted, &given)?, &Verdict::Clean),
        Passed::equal(&Walked::verdict(&unrooted, &given)?, &Verdict::Refused),
    ])
}

#[test]
fn a_finding_is_shown_under_the_root_the_run_was_given() -> Result<ExitCode, Failed> {
    let holding = Holding::from(Fixtures::files());
    let fixture = Location::from(FIXTURES).join(FREE);
    let judged = Judged::read(&holding, &Location::from(HERE), &[fixture], Shown::Gate);
    let mut err = Vec::new();
    judged.written(Shown::Gate, &mut Vec::new(), &mut err)?;
    Passed::equal(&String::from_utf8(err)?.contains("\n.fixtures/no_free_fns/src/free.rs:1: "), &true)
}

#[test]
fn a_timed_run_names_every_stage_it_walked_and_a_refused_root_still_names_what_it_spent() -> Result<ExitCode, Failed> {
    let held = Walked::held();
    let here = Location::from(HERE);
    let staged = Timed::staged(&held, &here, &[Location::from(WALKED)])?;
    let refused = Timed::staged(&held, &here, &[Location::from(NOWHERE)])?;
    Passed::all([
        Passed::equal(&Timed::named(&staged), &Walked::named(&STAGES)),
        Passed::equal(&Timed::named(&refused), &Walked::named(&[FOUND, RAN])),
    ])
}

impl Walked {
    fn held() -> Holding {
        Holding::from(Held::files())
    }

    fn verdict(holding: &Holding, root: &Location) -> Result<Verdict, Failed> {
        let roots = [root.clone()];
        let judged = Judged::read(holding, &Location::from(HERE), &roots, Shown::Gate);
        Ok(judged.written(Shown::Gate, &mut Vec::new(), &mut Vec::new())?)
    }

    fn named(said: &[&str]) -> BTreeSet<Named> {
        said.iter().map(|word| Named::new((*word).to_owned())).collect()
    }
}

impl Timed {
    fn staged(holding: &Holding, working: &Location, roots: &[Location]) -> Result<Vec<Timed>, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let judged = Judged::read(holding, working, roots, Shown::Timings);
        judged.written(Shown::Timings, &mut out, &mut err)?;
        let shown = String::from_utf8(out)?;
        Ok(Json::every(&shown).collect::<Result<Vec<Timed>, _>>()?)
    }

    fn named(timed: &[Timed]) -> BTreeSet<Named> {
        timed.iter().map(|each| each.stage.clone()).collect()
    }
}

impl Linted {
    fn of(gathered: &Gathered, fixture: &Location, flag: &str) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let arguments = [Argument::new(OsString::from(flag))];
        let verdict = Lint::from_args(&arguments).verdict(gathered, fixture, &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl Linted {
    fn shown(&self) -> String {
        format!("{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
