use std::collections::BTreeMap;

use detectors::{Families, Gold, Half, Scored};
use failure_derive::Embedded;
use file_ports::{Joint, Location, Text};
use json_ports::Json;
use lint::{Judged, Shown};
use lint_fixtures::LintFixtures;
use test_failure::{Embedded, Failed, Passed};
use workspace::Holding;

#[derive(Embedded)]
#[embedded(".scoring")]
struct Scoring;

#[test]
fn every_lint_fixture_shows_the_smells_and_families_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}

#[test]
fn every_half_of_a_gold_is_scored_against_the_families_of_the_checkouts_it_names() -> Result<Passed, Failed> {
    let scoring = Scoring::tree();
    let texts: BTreeMap<Location, Text> = scoring.held().map(|held| (held.path, held.text)).collect();
    let read = texts.get(&Location::from(".scoring/gold.toml")).ok_or("the gold is embedded beside its checkouts")?;
    let gold = Gold::read(read)?;
    let holding = Holding::from(texts);
    let shown = [Half::Tune, Half::Test].into_iter().map(|half| Scoring::said(&gold, half, &holding));
    let said = shown.collect::<Result<Vec<Text>, Failed>>()?;
    scoring.golden(&Location::from(".scoring/scored.txt")).checked(Joint::Run.joining(said))
}

impl Scoring {
    fn said(gold: &Gold, half: Half, holding: &Holding) -> Result<Text, Failed> {
        let flagged: BTreeMap<&Text, Families> = gold
            .commits(half)
            .into_iter()
            .map(|commit| {
                let working = Location::from(".scoring/checkouts").join(commit);
                let judged = Judged::read(holding, &working, &[Location::from(".")], Shown::Families);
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
