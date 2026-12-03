use std::num::NonZeroU32;

use grammar::Grammar;
use grammar::detail::{Cited, Delivery};
use grammar::report::BranchName;
use grammar::spec_line::SpecLine;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn every_spec_line_reads_back_as_it_was_rendered(
        cites in vec(("[a-z0-9-]{1,12}", any::<NonZeroU32>(), any::<bool>()), 0..5),
    ) {
        let delivery = |part: bool| if part { Delivery::Partial } else { Delivery::Complete };
        let cited: Vec<Cited<'_>> = cites
            .iter()
            .filter_map(|(project, detail, part)| Cited::new(project, *detail, delivery(*part)))
            .collect();
        prop_assert_eq!(cited.len(), cites.len());
        let line = SpecLine::new(cited);
        let rendered = line.to_string();
        prop_assert_eq!(SpecLine::read(&rendered), Some(line));
    }

    #[test]
    fn every_cited_detail_and_branch_name_reads_back_as_it_was_rendered(
        project in "[a-z0-9-]{1,12}",
        detail in any::<NonZeroU32>(),
        branch in "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}",
    ) {
        let cited = Cited::new(&project, detail, Delivery::Complete);
        let rendered = cited.map(|read| read.to_string());
        prop_assert_eq!(rendered.as_deref().and_then(Cited::read), cited);
        prop_assert_eq!(BranchName::read(&branch).map(|read| read.to_string()), Some(branch));
    }

    #[test]
    fn a_cited_project_is_lowercase_letters_digits_and_hyphens(
        named in "[a-z0-9-]{1,12}",
        misnamed in "[a-z0-9-]{0,4}[A-Z #_.][a-z0-9-]{0,4}|",
        detail in any::<NonZeroU32>(),
    ) {
        let cited = |project: &str| Cited::new(project, detail, Delivery::Complete).is_some();
        prop_assert_eq!([cited(&named), cited(&misnamed)], [true, false]);
    }
}
