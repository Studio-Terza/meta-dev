use lint_fixtures::LintFixtures;
use test_failure::{Failed, Passed};

#[test]
fn every_lint_fixture_prints_its_golden_findings() -> Result<Passed, Failed> {
    LintFixtures::checked()
}
