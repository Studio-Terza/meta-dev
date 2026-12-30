use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use console_ports::Argument;
use failure_derive::Embedded;
use file_ports::{Bytes, Location, Naming, Text};
use json_ports::Json;
use lint::Lint;
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype};
use sqlite_ports::Described;
use syntax::{Holding, Judged, Kept, Shown, Verdict};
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
const LIBRARY: &str = "src/lib.rs";
const GONE: &str = "src/gone.rs";
const SAID: &str = "pub struct Held;\n";
const NOWHERE: &str = "nowhere";
const FOUND: &str = "find";
const RAN: &str = "run";
const STAGES: [&str; 7] = ["claim", "find", "gather", "parse", "reduce", "run", "visit"];
const COUNTED: &str = "SELECT count(*) AS counted FROM people";
const NAMED: &str = "SELECT name FROM people WHERE id = ?1";
const TAKEN: &str = "SELECT taken FROM readings";
const SCHEMA: &str = "schema.sql";
const TABLES: &str = "CREATE TABLE people (id INTEGER, name TEXT); CREATE TABLE readings (taken INTEGER);";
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

#[derive(Debug, serde::Deserialize)]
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
    let holding = Holding::from(fixtures);
    Passed::all(folders.iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).unwrap_or_default();
        goldens
            .golden(&Location::from(format!("{GOLDENS}/{name}.txt")))
            .checked(Linted::of(&holding, fixture, SMELLS)?.shown())
    }))
}

#[test]
fn the_sealed_half_of_the_smells_prints_only_when_asked_by_name() -> Result<ExitCode, Failed> {
    let goldens = Goldens::tree();
    let holding = Holding::from(Fixtures::files());
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(SMELLED), SEALED)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SMELLED}_sealed.txt"))).checked(linted.shown())
}

#[test]
fn a_root_the_workspace_above_it_excludes_holds_no_crate_to_read() -> Result<ExitCode, Failed> {
    let goldens = Goldens::tree();
    let holding = Holding::from(Fixtures::files());
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(EXCLUDED), SMELLS)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SKIPPED}.txt"))).checked(linted.shown())
}

#[test]
fn the_reader_holds_the_text_of_every_file_it_is_handed_and_passes_over_what_was_missing() -> Result<ExitCode, Failed> {
    let held = Location::from(WALKED).join(LIBRARY);
    let absent = Location::from(WALKED).join(GONE);
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let read = BTreeMap::from([(held.clone(), Ok(Text::new(SAID.to_owned()))), (absent.clone(), Err(missing.into()))]);
    let holding = Holding::from(BTreeMap::<Location, Text>::new()).added(read);
    let said = Text::new(SAID.to_owned());
    Passed::all([
        Passed::equal(&holding.kept(&held, &said), &Kept::Same),
        Passed::equal(&holding.kept(&held, &Text::default()), &Kept::Other),
        Passed::equal(&holding.kept(&absent, &said), &Kept::Unread),
    ])
}

#[test]
fn a_file_held_as_bytes_is_text_when_it_decodes_and_unread_when_it_does_not() -> Result<ExitCode, Failed> {
    let text = Location::from(WALKED).join(LIBRARY);
    let undecoded = Location::from(WALKED).join(GONE);
    let held = BTreeMap::from([
        (text.clone(), Bytes::from(SAID)),
        (undecoded.clone(), Bytes::new(Walked::UNDECODED.to_vec())),
    ]);
    let holding = Holding::from(held);
    let said = Text::new(SAID.to_owned());
    Passed::all([
        Passed::equal(&holding.kept(&text, &said), &Kept::Same),
        Passed::equal(&holding.kept(&undecoded, &said), &Kept::Unread),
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
fn a_directory_names_the_files_held_right_inside_it() -> Result<ExitCode, Failed> {
    let names = |directory: &str| -> Vec<String> {
        Walked::held().names(&Location::from(directory)).iter().map(ToString::to_string).collect()
    };
    Passed::all([
        Passed::equal(&names(WALKED), &vec!["Cargo.toml".to_owned()]),
        Passed::equal(&names(NOWHERE), &Vec::new()),
    ])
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

#[test]
fn a_run_describes_every_store_query_the_sources_it_read_ask_for_by_a_schema_it_holds() -> Result<ExitCode, Failed> {
    let schema = Location::from(WALKED).join(SCHEMA);
    let built = BTreeMap::from([(schema.clone(), Ok(Text::new(TABLES.to_owned())))]);
    let held = Walked::held().added(built);
    let roots = [Location::from(WALKED)];
    let judged = Judged::read(&held, &Location::from(HERE), &roots, Shown::Gate);
    let described = judged.described(&held, &schema).ok_or("the schema is held")??;
    let asked = Described::all(TABLES, &[COUNTED, NAMED, TAKEN])?;
    let unheld = judged.described(&held, &Location::from(NOWHERE));
    Passed::all([
        Passed::equal(&Json::Compact.written(&described)?, &Json::Compact.written(&asked)?),
        Passed::equal(&unheld.is_none(), &true),
    ])
}

impl Walked {
    const UNDECODED: [u8; 2] = [0xf0, 0x9f];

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
    fn of(holding: &Holding, fixture: &Location, flag: &str) -> Result<Linted, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let arguments = [Argument::new(OsString::from(flag))];
        let verdict = Lint::from_args(&arguments).verdict(holding, fixture, &mut out, &mut err);
        Ok(Linted { verdict, out: String::from_utf8(out)?, err: String::from_utf8(err)? })
    }
}

impl Linted {
    fn shown(&self) -> String {
        format!("{:?}\n--- out\n{}--- err\n{}", self.verdict, self.out, self.err)
    }
}
