use std::ffi::{OsStr, OsString};
use std::process::{ExitCode, Termination};

use console_ports::{Answer, Argument, Environment, Exit, Inherited, Process, Shown, Variable, Variables};
use port_core::{Calls, Run};

#[derive(strum::IntoStaticStr, Clone, Copy, Debug)]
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
    assert!(said.is_ok_and(|line| AsRef::<str>::as_ref(&line) == "a progress line"));
    assert_eq!(snapshot.calls::<Shown>(), Calls::new(1));
}

#[test]
fn the_process_reads_its_variables() {
    assert!(Process.variable(OsStr::new("PATH")).is_some());
    assert_eq!(Process.variables().variable(OsStr::new("PATH")), Process.variable(OsStr::new("PATH")));
    assert_eq!(Process.variable(OsStr::new("CONSOLE_PORTS_SURELY_UNSET")), None);
}

#[test]
fn an_argument_spells_the_named_value_it_was_given_and_nothing_else() {
    let argument = Argument::new(OsString::from("--workspace"));
    assert!(argument.spells(Flag::Workspace).is_some());
    assert!(argument.spells(Flag::Harness).is_none());
    assert!(Argument::new(OsString::from("--workspac")).spells(Flag::Workspace).is_none());
    assert!(Argument::new(OsString::new()).spells(Flag::Workspace).is_none());
}

#[test]
fn fake_variables_answer_from_their_pairs() {
    let variables: Variables = [Variable::new(OsString::from("CI"), OsString::from("true"))].into_iter().collect();
    assert_eq!(variables.variable(OsStr::new("CI")), Some(OsString::from("true")));
    assert_eq!(variables.variable(OsStr::new("HOME")), None);
    assert_eq!(variables.variables().variable(OsStr::new("CI")), Some(OsString::from("true")));
}
