use file_ports::Text;
use graph::{Spent, Stage};
use json_derive::Ours;
use json_ports::Json;
use lint_fixtures::LintFixtures;
use test_failure::{Failed, Passed};
use variant_ports::Meaning;

#[derive(Debug, PartialEq, Eq, serde::Deserialize, Ours)]
struct Told {
    stage: Stage,
    said: Text,
}

#[test]
fn every_lint_fixture_is_answered_from_its_graph_as_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}

#[test]
fn what_a_stage_spent_is_told_once_beside_what_the_stage_does() -> Result<Passed, Failed> {
    let mut spent = Spent::default();
    let made = [Stage::Parse, Stage::Judge, Stage::Parse].map(|stage| spent.timed(stage, || stage));
    let written = spent.timings().map(|timing| Json::Compact.written(&timing)).collect::<Result<Vec<_>, _>>()?;
    let told = written.iter().map(Json::read::<Told>).collect::<Result<Vec<_>, _>>()?;
    let expected = [Stage::Parse, Stage::Judge].map(|stage| Told { stage, said: Text::told(&stage.meaning()) });
    Passed::all([
        Passed::equal(&made, &[Stage::Parse, Stage::Judge, Stage::Parse]),
        Passed::equal(told.as_slice(), expected.as_slice()),
    ])
}
