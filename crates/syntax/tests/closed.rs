use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;

use console_ports::Argument;
use file_ports::{Absent, Bytes, Location, Text};
use lint::{Holding, Lint, Root, Verdict};
use test_failure::{Embedded, Failed, Passed};

const FIXTURES: &str = ".fixtures";
const SMELLS: &str = "--smells";
const SMELLED: &str = "smells";
const PIPELINES: &str = "pipelines";
const BROKEN: &str = "broken";
const MANIFEST: &str = "Cargo.toml";
const SMELLS_FILE: &str = "smells.toml";
const UNREADABLE: [u8; 2] = [0xff, 0xfe];

#[derive(Embedded)]
#[embedded(".fixtures")]
struct Fixtures;

#[derive(Debug)]
struct Refused {
    verdict: Verdict,
    err: String,
}

#[derive(Debug)]
struct Run {
    root: Location,
    unread: Location,
    shown: Location,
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
        .map(|run| Refused::of(&unreadable(&run.unread), &run.root))
        .collect::<Result<Vec<Refused>, Failed>>()?;
    let told = |run: &Run| format!("cannot read {}: invalid data\n", run.shown.display());
    let shown: Vec<String> = refused.iter().map(|read| read.err.clone()).collect();
    let verdicts: Vec<Verdict> = refused.iter().map(|read| read.verdict).collect();
    Passed::all([
        Passed::equal(&shown, &runs.iter().map(told).collect::<Vec<String>>()),
        Passed::equal(&verdicts, &vec![Verdict::Refused; runs.len()]),
    ])
}

#[test]
fn a_root_named_as_itself_shows_each_path_it_holds_below_that_name() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::tree();
    let holding = Holding::from(fixtures.files().clone());
    let root = Location::from(FIXTURES).join(BROKEN);
    let named = Refused::named(&holding, &root)?;
    let here = Refused::of(&holding, &root)?;
    Passed::all([
        Passed::equal(&named.err.contains(".fixtures/broken/src/bad.rs:1"), &true),
        Passed::equal(&here.err.contains("src/bad.rs:1"), &true),
        Passed::equal(&(named.verdict, here.verdict), &(Verdict::Refused, Verdict::Refused)),
    ])
}

#[test]
fn a_holding_keeps_the_texts_it_holds_when_more_paths_are_added_from_files_that_hold_none() -> Result<ExitCode, Failed>
{
    let held = Location::from("held/one.rs");
    let absent = Location::from("held/two.rs");
    let holding = Holding::from(BTreeMap::from([(held.clone(), Text::new("fn one() {}".to_owned()))]));
    let added = holding.added(&Absent, std::slice::from_ref(&absent));
    let read = |path: &Location| match added.text(path) {
        Ok(text) => text.map(|read| read.read().to_owned()),
        Err(unread) => Some(unread.to_string()),
    };
    Passed::all([Passed::equal(&read(&held), &Some("fn one() {}".to_owned())), Passed::equal(&read(&absent), &None)])
}

impl Refused {
    fn of(holding: &Holding, root: &Location) -> Result<Refused, Failed> {
        let arguments = [Argument::new(OsString::from(SMELLS))];
        Refused::linted(holding, &Root::new(root.clone()), &arguments)
    }

    fn named(holding: &Holding, root: &Location) -> Result<Refused, Failed> {
        let arguments = [Argument::new(OsString::from(SMELLS)), Argument::new(OsString::from(root.as_os_str()))];
        Refused::linted(holding, &Root::new(Location::default()), &arguments)
    }

    fn linted(holding: &Holding, working: &Root, arguments: &[Argument]) -> Result<Refused, Failed> {
        let mut err = Vec::new();
        let verdict = Lint::from_args(arguments).verdict(holding, working, &mut Vec::new(), &mut err);
        Ok(Refused { verdict, err: String::from_utf8(err)? })
    }
}
