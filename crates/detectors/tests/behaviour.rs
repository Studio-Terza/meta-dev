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

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = ".scoring/gold.toml")]
    Gold,
    #[strum(to_string = ".scoring/scored.txt")]
    Scored,
    #[strum(to_string = ".scoring/checkouts")]
    Checkouts,
    #[strum(to_string = ".")]
    Whole,
}

#[derive(derive_more::Display, Debug)]
#[display("--- {half}\n{lines}")]
struct Halved {
    half: Half,
    lines: Text,
}

#[test]
fn every_lint_fixture_shows_the_smells_and_families_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}

#[test]
fn every_half_of_a_gold_is_scored_against_the_families_of_the_checkouts_it_names() -> Result<Passed, Failed> {
    let scoring = Scoring::tree();
    let texts: BTreeMap<Location, Text> = scoring.held().map(|held| (held.path, held.text)).collect();
    let gold = texts.get(&Location::from(Kept::Gold)).map(Gold::read).transpose()?.unwrap_or_default();
    let holding = Holding::from(texts);
    let shown = [Half::Tune, Half::Test].into_iter().map(|half| Halved::scored(&gold, half, &holding));
    let said = shown.collect::<Result<Vec<Halved>, Failed>>()?;
    scoring.golden(&Location::from(Kept::Scored)).checked(Joint::Run.joining(said))
}

impl From<Kept> for Location {
    fn from(kept: Kept) -> Location {
        Location::from(&Text::told(&kept))
    }
}

impl Halved {
    fn scored(gold: &Gold, half: Half, holding: &Holding) -> Result<Halved, Failed> {
        let flagged: BTreeMap<&Text, Families> = gold
            .commits(half)
            .into_iter()
            .map(|commit| {
                let working = Location::from(Kept::Checkouts).join(commit);
                let judged = Judged::read(holding, &working, &[Location::from(Kept::Whole)], Shown::Families);
                judged.made(|families| (commit, families))
            })
            .collect();
        let scored = gold.scored(half, &flagged);
        let tally = Scored::tally(&scored);
        let written = scored.iter().map(|each| Json::Compact.written(each)).chain([Json::Compact.written(&tally)]);
        let lines = Joint::Lines.joining(written.collect::<Result<Vec<Text>, _>>()?);
        Ok(Halved { half, lines })
    }
}
