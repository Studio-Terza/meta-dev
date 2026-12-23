use std::ffi::{OsStr, OsString};
use std::process::{ExitCode, Termination};

use console_ports::{Answer, Argument, Environment, Exit, Flushed, Inherited, Process, Shown, Variable, Variables};
use number_ports::Count;
use port_core::Run;

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    #[strum(serialize = "--workspace")]
    Workspace,
    #[strum(serialize = "--harness")]
    Harness,
}

#[test]
fn the_process_answers_with_its_arguments_and_the_answer_s_code() {
    let expected = Inherited.arguments();
    let code = Process::tell(|arguments| Answer::from(if arguments == expected { Exit::Clean } else { Exit::Failed }));
    assert_eq!(code, Exit::Clean);
    assert_eq!(Process::tell(|_| Answer::from(Exit::Failed)), Exit::Failed);
    assert_eq!([Exit::Clean, Exit::Failed].map(Exit::report), [ExitCode::SUCCESS, ExitCode::FAILURE]);
}

#[test]
fn an_answer_gathers_what_it_shows_and_keeps_its_complaint() {
    let answer = Answer::answered(Err("c")).showing("a").showing("b");
    let shown = answer.made(|shown, complaint, code| (shown.read().to_owned(), complaint.read().to_owned(), code));
    assert_eq!(shown, ("ab".to_owned(), "c\n".to_owned(), Exit::Failed));
}

#[test]
fn the_process_says_a_line_on_standard_output_as_it_goes() {
    let run = Run::root();
    let said = run.port(Process).ask(Shown::said("a progress line"));
    let snapshot = run.finish();
    assert!(said.is_ok_and(|flushed| flushed == Flushed));
    assert_eq!(snapshot.calls::<Shown>(), Count::new(1));
}

#[test]
fn the_process_reads_its_variables() {
    assert!(Process.variable(OsStr::new("PATH")).is_some());
    assert_eq!(Process.variables().variable(OsStr::new("PATH")), Process.variable(OsStr::new("PATH")));
    assert_eq!(Process.variable(OsStr::new("CONSOLE_PORTS_SURELY_UNSET")), None);
}

#[test]
fn an_argument_reads_as_the_value_it_names_and_nothing_else() {
    let named = |spoken: &str| Argument::new(OsString::from(spoken)).named::<Flag>();
    assert_eq!(named("--workspace"), Some(Flag::Workspace));
    assert_eq!(named("--harness"), Some(Flag::Harness));
    assert_eq!(named("--workspac"), None);
    assert_eq!(named(""), None);
}

#[test]
fn fake_variables_answer_from_their_pairs() {
    let variables: Variables = [Variable::new(OsString::from("CI"), OsString::from("true"))].into_iter().collect();
    assert_eq!(variables.variable(OsStr::new("CI")), Some(OsString::from("true")));
    assert_eq!(variables.variable(OsStr::new("HOME")), None);
    assert_eq!(variables.variables().variable(OsStr::new("CI")), Some(OsString::from("true")));
}
