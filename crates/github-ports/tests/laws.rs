use github_ports::{Annotation, OutputName, OutputValue, StepOutput};
use port_core::Protocol;
use test_failure::{Drawn, Failed, Passed};

#[test]
fn every_rendered_value_reads_back_as_it_was_rendered() -> Result<Passed, Failed> {
    Passed::all([Passed::parsed::<Annotation>(&Drawn::any()), Passed::parsed::<StepOutput>(&Drawn::any())])
}

#[test]
fn a_step_output_name_is_a_letter_or_underscore_then_letters_digits_underscores_or_dashes() -> Result<Passed, Failed> {
    let names = Drawn::of("[A-Za-z_][A-Za-z0-9_-]{0,12}");
    let misnames = Drawn::of("[0-9-][A-Za-z0-9_-]{0,8}|[A-Za-z_]{1,4}[ =.:/][A-Za-z0-9_-]{0,4}|");
    Passed::always(&Drawn::of((names, misnames)), |(named, misnamed)| {
        Passed::equal(&[OutputName::try_new(named).is_ok(), OutputName::try_new(misnamed).is_ok()], &[true, false])
    })
}

#[test]
fn a_step_output_value_keeps_its_one_line_and_refuses_a_second() -> Result<Passed, Failed> {
    let cases = Drawn::of((Drawn::<OutputName>::any(), Drawn::of("[^\n]{0,24}"), Drawn::of("[^\n]{0,8}\n[^\n]{0,8}")));
    Passed::always(&cases, |(name, line, broken)| {
        let rendered = StepOutput::new(name.clone(), OutputValue::try_new(line.clone())?).to_string();
        let bare = StepOutput::new(name, OutputValue::try_new(String::new())?).to_string();
        Passed::all([
            Passed::equal(&(rendered.contains(&line), rendered.len() - bare.len()), &(true, line.len())),
            Passed::equal(&OutputValue::try_new(broken).is_err(), &true),
        ])
    })
}

#[test]
fn every_github_actions_reading_is_marked_with_its_protocol() -> Result<Passed, Failed> {
    Passed::always(&Drawn::of((Drawn::<Annotation>::any(), Drawn::<StepOutput>::any())), |(annotation, output)| {
        let marked = Marked(annotation.clone(), output.clone());
        Passed::equal(&(marked.0, marked.1), &(annotation, output))
    })
}

#[derive(Debug)]
struct Marked<A: Protocol, S: Protocol>(A, S);
