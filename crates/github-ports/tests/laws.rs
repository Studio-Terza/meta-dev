use std::process::ExitCode;

use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use port_core::Protocol;
use test_failure::{Drawn, Failed, Passed};

test_failure::round_trips! {
    parsed Annotation => Drawn::any();
    parsed StepOutput => Drawn::any();
}

#[test]
fn a_step_output_name_is_a_letter_or_underscore_then_letters_digits_underscores_or_dashes() -> Result<ExitCode, Failed>
{
    let names = Drawn::of("[A-Za-z_][A-Za-z0-9_-]{0,12}");
    let misnames = Drawn::of("[0-9-][A-Za-z0-9_-]{0,8}|[A-Za-z_]{1,4}[ =.:/][A-Za-z0-9_-]{0,4}|");
    Passed::always(&Drawn::of((names, misnames)), |(named, misnamed)| {
        Passed::equal(&[named, misnamed].map(|text| text.parse::<OutputName>().is_ok()), &[true, false])
    })
}

#[test]
fn a_step_output_value_keeps_its_one_line_and_refuses_a_second() -> Result<ExitCode, Failed> {
    let cases = Drawn::of((Drawn::<OutputName>::any(), Drawn::of("[^\n]{0,24}"), Drawn::of("[^\n]{0,8}\n[^\n]{0,8}")));
    Passed::always(&cases, |(name, line, broken)| {
        let rendered = StepOutput::new(name.clone(), line.parse()?).to_string();
        let bare = StepOutput::new(name, "".parse()?).to_string();
        Passed::all([
            Passed::equal(&OutputValue::showing(&line)?, &line.parse()?),
            Passed::equal(&OutputValue::showing(&broken).is_err(), &true),
            Passed::equal(&(rendered.contains(&line), rendered.len() - bare.len()), &(true, line.len())),
            Passed::equal(&broken.parse::<OutputValue>().is_err(), &true),
        ])
    })
}

#[test]
fn an_annotation_s_message_says_what_it_is_shown() {
    let annotation = Annotation::new(Level::Notice, Message::said(&format_args!("{} of {}", "1", "2")));
    assert_eq!(annotation.to_string(), "::notice::1 of 2\n");
}

#[test]
fn every_github_actions_reading_is_marked_with_its_protocol() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::of((Drawn::<Annotation>::any(), Drawn::<StepOutput>::any())), |(annotation, output)| {
        let marked = Marked(annotation.clone(), output.clone());
        Passed::equal(&(marked.0, marked.1), &(annotation, output))
    })
}

#[derive(Debug)]
struct Marked<A: Protocol, S: Protocol>(A, S);
