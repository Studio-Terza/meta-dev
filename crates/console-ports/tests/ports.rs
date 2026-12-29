use std::ffi::{OsStr, OsString};

use std::process::ExitCode;

use console_ports::{Answer, Argument, Environment, Process, Shown, Variable, Variables};
use file_ports::Location;
use port_core::Run;

#[test]
fn the_process_answers_with_its_arguments_and_the_answer_s_code() {
    let expected: Vec<Argument> = std::env::args_os().skip(1).map(Argument::new).collect();
    let code = Process::tell(|arguments| Answer::new(ExitCode::from(u8::from(arguments != expected))));
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(Process::tell(|_| Answer::new(ExitCode::FAILURE)), ExitCode::FAILURE);
}

#[test]
fn an_argument_names_the_path_it_spells() {
    assert_eq!(Location::from(&Argument::new(OsString::from("/w/a.txt"))), Location::from("/w/a.txt"));
}

#[test]
fn an_answer_gathers_what_it_shows_and_keeps_its_complaint() {
    let answer = Answer::complained(ExitCode::FAILURE, "c").showing("a").showing("b");
    let [mut out, mut err] = [Vec::new(), Vec::new()];
    assert_eq!(answer.written(&mut out, &mut err), ExitCode::FAILURE);
    assert_eq!([out, err], [b"ab".to_vec(), b"c".to_vec()]);
}

#[test]
fn the_process_says_a_line_on_standard_output_as_it_goes() {
    let run = Run::root();
    let said = run.port(Process).ask(Shown::said("a progress line"));
    let snapshot = run.finish();
    assert!(said.is_ok_and(|line| AsRef::<str>::as_ref(&line) == "a progress line"));
    assert_eq!(snapshot.to_string(), "console_ports::answer::boundary::Shown 1");
}

#[test]
fn the_process_reads_its_variables() {
    assert!(Process.variable(OsStr::new("PATH")).is_some());
    assert_eq!(Process.variables().variable(OsStr::new("PATH")), Process.variable(OsStr::new("PATH")));
    assert_eq!(Process.variable(OsStr::new("CONSOLE_PORTS_SURELY_UNSET")), None);
}

#[test]
fn fake_variables_answer_from_their_pairs() {
    let variables: Variables = [Variable::new(OsString::from("CI"), OsString::from("true"))].into_iter().collect();
    assert_eq!(variables.variable(OsStr::new("CI")), Some(OsString::from("true")));
    assert_eq!(variables.variable(OsStr::new("HOME")), None);
    assert_eq!(variables.spelled("CI"), Some(String::from("true")));
    assert_eq!(variables.spelled("HOME"), None);
    assert_eq!(variables.variables().variable(OsStr::new("CI")), Some(OsString::from("true")));
}
