use std::ffi::{OsStr, OsString};

use std::process::ExitCode;

use console_ports::{Answer, Argument, Complaint, Environment, Heard, Process, Shown, Variable, Variables};
use file_ports::Location;
use port_core::{Calls, Run};

#[test]
fn the_process_answers_with_its_arguments_and_the_answer_s_code() {
    let expected: Vec<Argument> = std::env::args_os().skip(1).map(Argument::new).collect();
    let code = Process::tell(|arguments| Answer::new(ExitCode::from(u8::from(arguments != expected))));
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(Process::tell(|_| Answer::new(ExitCode::FAILURE)), ExitCode::FAILURE);
}

#[test]
fn an_answer_gathers_what_it_shows_and_keeps_its_complaint() {
    let answer = Answer::complained(ExitCode::FAILURE, "c").showing("a").showing("b");
    assert_eq!(AsRef::<Shown>::as_ref(&answer).read(), "ab");
    assert_eq!(AsRef::<Complaint>::as_ref(&answer).read(), "c");
    assert_eq!(answer.code(), ExitCode::FAILURE);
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
fn fake_variables_answer_from_their_pairs() {
    let variables: Variables = [Variable::new(OsString::from("CI"), OsString::from("true"))].into_iter().collect();
    assert_eq!(variables.variable(OsStr::new("CI")), Some(OsString::from("true")));
    assert_eq!(variables.variable(OsStr::new("HOME")), None);
    assert_eq!(variables.variables().variable(OsStr::new("CI")), Some(OsString::from("true")));
}

#[test]
fn fake_variables_hear_the_input_they_are_given_and_nothing_otherwise() {
    let quiet: Variables = Vec::<Variable>::new().into_iter().collect();
    let heard = quiet.clone().hearing(Heard::new(String::from("a line in")));
    assert_eq!(heard.input().map_err(|failure| failure.kind()), Ok(Heard::new(String::from("a line in"))));
    assert_eq!(quiet.input().map_err(|failure| failure.kind()), Ok(Heard::new(String::new())));
}

#[test]
fn an_argument_reads_as_a_path_as_text_and_as_its_spelling() {
    let spoken = Argument::new(OsString::from("crates/a.rs"));
    assert_eq!(spoken.path(), Location::from("crates/a.rs"));
    assert_eq!(spoken.text(), Some("crates/a.rs"));
    assert_eq!(spoken.lossy(), "crates/a.rs");
    assert_eq!(spoken, *"crates/a.rs");
    assert_ne!(spoken, *"crates/b.rs");
}
