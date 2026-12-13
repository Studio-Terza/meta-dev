use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use console_ports::Argument;
use file_ports::{Bytes, FileFailure, Location, Naming, Text};
use json_ports::Json;
use lint::{Lint, Root};
use newtype::{Deserialize, Newtype};
use syntax::{Families, Gold, Half, Holding, Judged, Scored, Shown, Verdict};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const FAMILIES: &str = "--families";
const PIPELINES: &str = "pipelines";
const BROKEN: &str = "broken";
const MANIFEST: &str = "Cargo.toml";
const SMELLS_FILE: &str = "smells.toml";
const UNREADABLE: [u8; 2] = [0xff, 0xfe];
const EXCLUDED: &str = "members/libs/skipped";
const SKIPPED: &str = "members_skipped";
const WALKED: &str = ".tree";
const LIBRARY: &str = "src/lib.rs";
const GONE: &str = "src/gone.rs";
const SAID: &str = "pub struct Held;\n";
const NOWHERE: &str = "nowhere";
const FOUND: &str = "find";
const RAN: &str = "run";
const STAGES: [&str; 13] = [
    "afford", "claim", "find", "gather", "intern", "judge", "parse", "read", "reduce", "resolve", "run", "state",
    "visit",
];
const COUNTED: &str = "SELECT count(*) AS counted FROM people";
const NAMED: &str = "SELECT name FROM people WHERE id = ?1";
const TAKEN: &str = "SELECT taken FROM readings";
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
fn a_root_the_workspace_above_it_excludes_holds_no_crate_to_read() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let holding = Holding::from(fixtures.files().clone());
    let linted = Linted::of(&holding, &Location::from(FIXTURES).join(EXCLUDED), SMELLS)?;
    goldens.golden(&Location::from(format!("{GOLDENS}/{SKIPPED}.txt"))).checked(linted.shown())
}

#[test]
fn the_reader_holds_the_text_of_every_file_it_is_handed_and_passes_over_what_was_missing() -> Result<ExitCode, Failed> {
    let held = Location::from(WALKED).join(LIBRARY);
    let absent = Location::from(WALKED).join(GONE);
    let text = Text::new(SAID.to_owned());
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let handed = BTreeMap::from([(held.clone(), Ok(text.clone())), (absent.clone(), Err(missing.into()))]);
    let holding = Holding::from(BTreeMap::<Location, Text>::new()).added(handed);
    let read = [holding.text(&held), holding.text(&absent)].map(Walked::said);
    Passed::equal(&read, &[text.read().to_owned(), String::new()])
}

#[test]
fn a_file_held_as_bytes_is_text_when_it_decodes_and_refuses_the_run_when_it_does_not() -> Result<ExitCode, Failed> {
    let text = Location::from(WALKED).join(LIBRARY);
    let undecoded = Location::from(WALKED).join(GONE);
    let held = BTreeMap::from([
        (text.clone(), Bytes::from(SAID)),
        (undecoded.clone(), Bytes::new(Walked::UNDECODED.to_vec())),
    ]);
    let holding = Holding::from(held);
    let read = [holding.text(&text), holding.text(&undecoded)].map(Walked::said);
    Passed::equal(&read, &[SAID.to_owned(), String::from("invalid data")])
}

#[test]
fn a_run_reads_the_tree_at_the_root_the_reader_canonicalised_for_it() -> Result<ExitCode, Failed> {
    let given = Location::from(NOWHERE);
    let rooted = Walked::held(&Held::tree()).rooted(&given, Ok(Location::from(WALKED)));
    let unrooted = Walked::held(&Held::tree());
    Passed::all([
        Passed::equal(&Walked::verdict(&rooted, &given)?, &Verdict::Violations),
        Passed::equal(&Walked::verdict(&unrooted, &given)?, &Verdict::Refused),
    ])
}

#[test]
fn a_timed_run_names_every_stage_it_walked_and_a_refused_root_still_names_what_it_spent() -> Result<ExitCode, Failed> {
    let held = Walked::held(&Held::tree());
    let here = Location::from(HERE);
    let staged = Timed::staged(&held, &here, &[Location::from(WALKED)])?;
    let refused = Timed::staged(&held, &here, &[Location::from(NOWHERE)])?;
    Passed::all([
        Passed::equal(&Timed::named(&staged), &Walked::named(&STAGES)),
        Passed::equal(&Timed::named(&refused), &Walked::named(&[FOUND, RAN])),
    ])
}

#[test]
fn a_run_tells_every_store_query_the_sources_it_read_ask_for() -> Result<ExitCode, Failed> {
    let held = Walked::held(&Held::tree());
    let here = Location::from(HERE);
    let roots = [Location::from(WALKED)];
    let judged = Judged::read(&held, &here, &roots, Shown::Gate);
    let asked = Walked::asked(&[COUNTED, NAMED, TAKEN]);
    Passed::equal(judged.queries(), &asked)
}

impl Walked {
    const UNDECODED: [u8; 2] = [0xf0, 0x9f];

    fn held(tree: &test_failure::Tree) -> Holding {
        Holding::from(tree.files().clone())
    }

    fn verdict(holding: &Holding, root: &Location) -> Result<Verdict, Failed> {
        let roots = [root.clone()];
        let judged = Judged::read(holding, &Location::from(HERE), &roots, Shown::Gate);
        Ok(judged.written(Shown::Gate, &mut Vec::new(), &mut Vec::new())?)
    }

    fn named(said: &[&str]) -> BTreeSet<Named> {
        said.iter().map(|word| Named::new((*word).to_owned())).collect()
    }

    fn said(read: Result<Option<&Text>, FileFailure>) -> String {
        match read {
            Ok(Some(text)) => text.read().to_owned(),
            Ok(None) => String::new(),
            Err(failure) => failure.to_string(),
        }
    }

    fn asked(queries: &[&str]) -> BTreeSet<String> {
        queries.iter().map(|query| (*query).to_owned()).collect()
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
