use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Display;
use std::{io, slice};

use console_ports::{Answer, Argument, Exit};
use failure_derive::Embedded;
use file_ports::{Bytes, Joint, Location, Naming, Text};
use json_ports::Json;
use lint::{Lint, Root};
use syntax::{Families, Gold, Half, Judged, Scored, Shown};
use test_failure::{Embedded, Failed, Passed, Tree};
use workspace::Holding;

const FIXTURES: &str = ".fixtures";
const GOLDENS: &str = "goldens";
const SMELLS: &str = "--smells";
const SEALED: &str = "--smells=test";
const SMELLED: &str = "smells";
const FAMILIES: &str = "--families";
const PIPELINES: &str = "pipelines";
const EXCLUDED: &str = "members/libs/skipped";
const SKIPPED: &str = "members_skipped";
const WALKED: &str = ".tree";
const LIBRARY: &str = "src/lib.rs";
const GONE: &str = "src/gone.rs";
const SAID: &str = "pub struct Held;\n";
const NOWHERE: &str = "nowhere";
const FOUND: &str = "find";
const RAN: &str = "run";
const STAGES: [&str; 10] = ["afford", "find", "intern", "judge", "parse", "read", "resolve", "run", "speak", "visit"];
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

#[derive(Debug, serde::Deserialize)]
struct Timed {
    stage: Text,
}

#[derive(Debug)]
struct Linted;

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<Passed, Failed> {
    let fixtures = Fixtures::tree();
    let goldens = Goldens::tree();
    let holding = Scoring::holding(&fixtures);
    Passed::all(fixtures.folders(&Location::from(FIXTURES)).iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).ok_or("a fixture is a named folder")?;
        goldens
            .golden(&Location::from(format!("{GOLDENS}/{name}.txt")))
            .checked(Linted::said(&holding, fixture, SMELLS))
    }))
}

#[test]
fn the_sealed_half_of_the_smells_prints_only_when_asked_by_name() -> Result<Passed, Failed> {
    let holding = Scoring::holding(&Fixtures::tree());
    let linted = Linted::said(&holding, &Location::from(FIXTURES).join(SMELLED), SEALED);
    Goldens::tree().golden(&Location::from(format!("{GOLDENS}/{SMELLED}_sealed.txt"))).checked(linted)
}

#[test]
fn the_pipelines_fixture_reports_its_golden_families() -> Result<Passed, Failed> {
    let holding = Scoring::holding(&Fixtures::tree());
    let linted = Linted::said(&holding, &Location::from(FIXTURES).join(PIPELINES), FAMILIES);
    Goldens::tree().golden(&Location::from(format!("{GOLDENS}/{PIPELINES}_families.txt"))).checked(linted)
}

#[test]
fn a_root_the_workspace_above_it_excludes_holds_no_crate_to_read() -> Result<Passed, Failed> {
    let holding = Scoring::holding(&Fixtures::tree());
    let linted = Linted::said(&holding, &Location::from(FIXTURES).join(EXCLUDED), SMELLS);
    Goldens::tree().golden(&Location::from(format!("{GOLDENS}/{SKIPPED}.txt"))).checked(linted)
}

#[test]
fn the_reader_holds_the_text_of_every_file_it_is_handed_and_passes_over_what_was_missing() -> Result<Passed, Failed> {
    let held = Location::from(WALKED).join(LIBRARY);
    let absent = Location::from(WALKED).join(GONE);
    let text = Text::from(SAID);
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let read = BTreeMap::from([(held.clone(), Ok(text.clone())), (absent.clone(), Err(missing.into()))]);
    let holding = Holding::from(BTreeMap::<Location, Text>::new()).added(read);
    Passed::all([Passed::equal(&holding.text(&held), &Some(&text)), Passed::equal(&holding.text(&absent), &None)])
}

#[test]
fn a_file_held_as_bytes_is_text_when_it_decodes_and_unread_when_it_does_not() -> Result<Passed, Failed> {
    let text = Location::from(WALKED).join(LIBRARY);
    let undecoded = Location::from(WALKED).join(GONE);
    let held = BTreeMap::from([
        (text.clone(), Bytes::from(SAID)),
        (undecoded.clone(), Bytes::new(Walked::UNDECODED.to_vec())),
    ]);
    let holding = Holding::from(held);
    let said = Text::from(SAID);
    Passed::all([Passed::equal(&holding.text(&text), &Some(&said)), Passed::equal(&holding.text(&undecoded), &None)])
}

#[test]
fn a_run_reads_the_tree_at_the_root_the_reader_canonicalised_for_it() -> Result<Passed, Failed> {
    let given = Location::from(NOWHERE);
    let unrooted = Scoring::holding(&Held::tree());
    let rooted = Scoring::holding(&Held::tree()).rooted(&given, Ok(Location::from(WALKED)));
    let judged = |holding: &Holding| Ok(Walked::complaint(holding, &given)?.as_ref().contains(LIBRARY));
    let found: Result<Vec<bool>, Failed> = [&rooted, &unrooted].into_iter().map(judged).collect();
    Passed::equal(&found?, &vec![true, false])
}

#[test]
fn a_timed_run_names_every_stage_it_walked_and_a_refused_root_still_names_what_it_spent() -> Result<Passed, Failed> {
    let held = Scoring::holding(&Held::tree());
    let [staged, refused] = [WALKED, NOWHERE].map(|root| Timed::staged(&held, &Location::from(root)));
    Passed::all([
        Passed::equal(&staged?, &Walked::texts(STAGES)),
        Passed::equal(&refused?, &Walked::texts([FOUND, RAN])),
    ])
}

#[test]
fn a_run_tells_every_store_query_the_sources_it_read_ask_for() -> Result<Passed, Failed> {
    let held = Scoring::holding(&Held::tree());
    let judged = Judged::read(&held, &Location::from(HERE), &[Location::from(WALKED)], Shown::Gate);
    Passed::equal(judged.queries(), &Walked::texts([COUNTED, NAMED, TAKEN]))
}

impl Walked {
    const UNDECODED: [u8; 2] = [0xf0, 0x9f];

    fn complaint(holding: &Holding, root: &Location) -> Result<Text, Failed> {
        let judged = Judged::read(holding, &Location::from(HERE), slice::from_ref(root), Shown::Gate);
        let Answer { complaint, code, .. } = Answer::from(judged.told(Shown::Gate)?);
        Passed::equal(&code, &Exit::Failed)?;
        Ok(complaint)
    }

    fn texts(said: impl IntoIterator<Item: Display>) -> BTreeSet<Text> {
        said.into_iter().map(|word| Text::told(&word)).collect()
    }
}

impl Timed {
    fn staged(holding: &Holding, root: &Location) -> Result<BTreeSet<Text>, Failed> {
        let judged = Judged::read(holding, &Location::from(HERE), slice::from_ref(root), Shown::Timings);
        let shown = Text::told(&Answer::from(judged.told(Shown::Timings)?).shown);
        let timed = Json::every(&shown).collect::<Result<Vec<Timed>, _>>()?;
        Ok(timed.into_iter().map(|each| each.stage).collect())
    }
}

#[test]
fn every_half_of_a_gold_is_scored_against_the_families_of_the_checkouts_it_names() -> Result<Passed, Failed> {
    let scoring = Scoring::tree();
    let holding = Scoring::holding(&scoring);
    let golden = Location::from(GOLD);
    let read = scoring.held().find(|held| held.path == golden).ok_or("the gold is embedded beside its checkouts")?;
    let gold = Gold::read(&read.text)?;
    let shown = [Half::Tune, Half::Test].into_iter().map(|half| Scoring::said(&gold, half, &holding));
    let said = shown.collect::<Result<Vec<Text>, Failed>>()?;
    let expected = Goldens::tree().golden(&Location::from(format!("{GOLDENS}/{SCORED}.txt")));
    expected.checked(Joint::Run.joining(said))
}

impl Scoring {
    fn holding(tree: &Tree) -> Holding {
        Holding::from(tree.held().map(|held| (held.path, held.text)).collect::<BTreeMap<Location, Text>>())
    }

    fn said(gold: &Gold, half: Half, holding: &Holding) -> Result<Text, Failed> {
        let roots = [Location::from(HERE)];
        let flagged: BTreeMap<&Text, Families> = gold
            .commits(half)
            .into_iter()
            .map(|commit| {
                let working = Location::from(CHECKOUTS).join(commit);
                let judged = Judged::read(holding, &working, &roots, Shown::Families);
                judged.made(|families| (commit, families))
            })
            .collect();
        let scored = gold.scored(half, &flagged);
        let tally = Scored::tally(&scored);
        let written = scored.iter().map(|each| Json::Compact.written(each)).chain([Json::Compact.written(&tally)]);
        let lines = written.map(|line| Ok(format!("{}\n", line?))).collect::<Result<String, Failed>>()?;
        Ok(Text::new(format!("--- {half}\n{lines}")))
    }
}

impl Linted {
    fn said(holding: &Holding, fixture: &Location, flag: impl Display) -> Text {
        let lint = Lint::from_args(&[Argument::new(OsString::from(flag.to_string()))]);
        let told = lint.told(holding, &Root::new(fixture.clone()));
        let Answer { shown, complaint, code } = Answer::from(told.map(Answer::from));
        Text::told(&format_args!("{code:?}\n--- out\n{shown}--- err\n{complaint}"))
    }
}
