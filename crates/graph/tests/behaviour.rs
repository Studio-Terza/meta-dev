use graph::{Spent, Stage};
use json_ports::Json;
use lint_fixtures::LintFixtures;
use test_failure::{Failed, Passed};

#[test]
fn every_lint_fixture_is_answered_from_its_graph_as_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}

#[test]
fn what_a_stage_spent_is_told_once_beside_what_the_stage_does() -> Result<Passed, Failed> {
    let mut spent = Spent::default();
    let made = [Stage::Parse, Stage::Judge, Stage::Parse].map(|stage| spent.timed(stage, || stage));
    let told: Vec<String> = spent.timings().map(|timing| format!("{timing:?}")).collect();
    let stages: Vec<bool> = ["Parse", "Judge"].iter().zip(&told).map(|(stage, line)| line.contains(stage)).collect();
    let written = spent.timings().map(|timing| Json::Compact.written(&timing)).collect::<Result<Vec<_>, _>>()?;
    Passed::all([
        Passed::equal(&made, &[Stage::Parse, Stage::Judge, Stage::Parse]),
        Passed::equal(&(told.len(), stages), &(2, vec![true, true])),
        Passed::equal(&written.iter().all(|line| line.as_ref().contains("said")), &true),
    ])
}
