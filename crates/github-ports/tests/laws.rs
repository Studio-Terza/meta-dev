use github_ports::{Annotation, StepOutput};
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
}
