use std::num::NonZeroU32;

use grammar::detail::{Cited, Delivery};
use grammar::report::BranchName;
use grammar::rulings::Rulings;
use grammar::spec_line::SpecLine;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};

test_failure::round_trips! {
    read SpecLine => "spec: ([a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?(, [a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?){0,3})?";
    read Cited => "[a-z0-9-]{1,12}#D[1-9][0-9]{0,8}";
    read BranchName => "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}";
    read Rulings => "Earlier owner rulings bearing on this, by level:\n((ideal|high|feature|impl): [a-z#0-9]([a-z#0-9 :]{0,9}[a-z#0-9:])?\n(  [0-9a-f_-]{1,8} 20[0-9]{2}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])(, answering \"[a-z ?]{1,8}\")?: [a-z .:\"]{0,10}\n(    [a-z .:\"]{0,10}\n){0,2}){0,3}){0,3}";
}

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn a_cited_project_is_lowercase_letters_digits_and_hyphens(
        named in "[a-z0-9-]{1,12}",
        misnamed in "[a-z0-9-]{0,4}[A-Z #_.][a-z0-9-]{0,4}|",
        detail in any::<NonZeroU32>(),
    ) {
        let cited = |project: &str| Cited::new(project, detail, Delivery::Complete).is_some();
        prop_assert_eq!([cited(&named), cited(&misnamed)], [true, false]);
    }

    #[test]
    fn a_spec_line_renders_the_details_it_was_built_from(
        project in "[a-z0-9-]{1,12}",
        detail in any::<NonZeroU32>(),
    ) {
        let cited = Cited::new(&project, detail, Delivery::Partial);
        let line = SpecLine::new(cited.into_iter().collect());
        prop_assert_eq!(line.to_string(), format!("spec: {project}#D{detail} (part)"));
    }
}
