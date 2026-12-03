use github_ports::{Annotation, OutputName, OutputValue, StepOutput, Unassignable};
use port_core::Protocol;
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use proptest::test_runner::{Config, RngSeed};

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn every_workflow_command_and_step_output_reads_back_as_it_was_rendered(
        annotation in any::<Annotation>(),
        output in any::<StepOutput>(),
    ) {
        prop_assert_eq!(annotation.to_string().parse::<Annotation>().map_err(|unread| unread.to_string()), Ok(annotation));
        prop_assert_eq!(output.to_string().parse::<StepOutput>().map_err(|unread| unread.to_string()), Ok(output));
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

    #[test]
    fn a_step_output_value_keeps_its_one_line_and_refuses_a_second(
        name in any::<OutputName>(),
        line in "[^\n]{0,24}",
        broken in "[^\n]{0,8}\n[^\n]{0,8}",
    ) {
        let unkept = |refused: Unassignable| TestCaseError::fail(refused.to_string());
        let rendered = StepOutput::new(name.clone(), OutputValue::try_new(line.clone()).map_err(unkept)?).to_string();
        let bare = StepOutput::new(name, OutputValue::try_new(String::new()).map_err(unkept)?).to_string();
        prop_assert_eq!((rendered.contains(&line), rendered.len() - bare.len()), (true, line.len()));
        prop_assert!(OutputValue::try_new(broken).is_err());
    }

    #[test]
    fn every_github_actions_reading_is_marked_with_its_protocol(annotation in any::<Annotation>(), output in any::<StepOutput>()) {
        let marked = Marked(annotation.clone(), output.clone());
        prop_assert_eq!((marked.0, marked.1), (annotation, output));
    }
}

#[derive(Debug)]
struct Marked<A: Protocol, S: Protocol>(A, S);
