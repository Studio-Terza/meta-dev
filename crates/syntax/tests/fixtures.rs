use lint_fixtures::LintFixtures;
use test_failure::{Failed, Passed};

#[test]
fn every_lint_fixture_reads_as_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}
