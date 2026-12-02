use github_ports::{Annotation, OutputName, StepOutput};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn every_workflow_command_and_step_output_reads_back_as_it_was_rendered(
        annotation in any::<Annotation>(),
        output in any::<StepOutput>(),
    ) {
        prop_assert_eq!(Annotation::read(&annotation.to_string()), Some(annotation));
        prop_assert_eq!(StepOutput::read(&output.to_string()).map_err(|unread| unread.to_string()), Ok(output));
    }

    #[test]
    fn a_step_output_name_is_a_letter_or_underscore_then_letters_digits_underscores_or_dashes(
        named in "[A-Za-z_][A-Za-z0-9_-]{0,12}",
        misnamed in "[0-9-][A-Za-z0-9_-]{0,8}|[A-Za-z_]{1,4}[ =.:/][A-Za-z0-9_-]{0,4}|",
    ) {
        prop_assert_eq!(
            [OutputName::try_new(named).is_ok(), OutputName::try_new(misnamed).is_ok()],
            [true, false]
        );
    }
}
