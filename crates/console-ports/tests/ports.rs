use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::{ExitCode, Termination};

use console_ports::{Answer, Argument, Environment, Exit, Flushed, Process, Rehearsed, Shown, Told, Variable};
use file_ports::{Location, Text};
use number_ports::Count;
use port_core::Run;

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    #[strum(serialize = "--workspace")]
    Workspace,
    #[strum(serialize = "--harness")]
    Harness,
}

struct Refusing;

struct Spoken;

impl Write for Refusing {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("refused"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Spoken {
    fn word(spoken: &str) -> Argument {
        Argument::new(OsString::from(spoken))
    }
}

#[test]
fn the_process_answers_with_its_arguments_and_the_answer_s_code() {
    let spoken = env::args_os().skip(1).map(Argument::new).collect::<Vec<Argument>>();
    let code = Process::tell(|arguments| Answer::from(if arguments == spoken { Exit::Clean } else { Exit::Failed }));
    assert_eq!(code, Exit::Clean);
    assert_eq!(Process::tell(|_| Answer::from(Exit::Failed)), Exit::Failed);
    assert_eq!([Exit::Clean, Exit::Failed].map(Exit::report), [ExitCode::SUCCESS, ExitCode::FAILURE]);
}

#[test]
fn an_answer_writes_what_it_shows_and_its_complaint_and_fails_when_it_cannot() {
    let answer = Answer::from(Err::<Answer, _>("c")).showing("a").showing("b");
    let [mut out, mut err] = [Vec::new(), Vec::new()];
    assert!(answer.written(&mut out, &mut err).is_ok_and(|flushed| flushed == Flushed));
    assert_eq!((out, err), (b"ab".to_vec(), b"c\n".to_vec()));
    assert_eq!((answer.shown.to_string().as_str(), answer.code), ("ab", Exit::Failed));
    let clean = Answer::from(Ok::<_, String>(Answer::from(Exit::Clean).showing("a")));
    assert_eq!(clean, Answer { shown: Shown::said("a"), complaint: Text::default(), code: Exit::Clean });
    assert!(clean.written(&mut Refusing, &mut Vec::new()).is_err());
    assert!(answer.written(&mut Vec::new(), &mut Refusing).is_err());
}

#[test]
fn a_run_that_told_a_complaint_failed_and_every_line_it_told_ends() {
    let shown = vec![Text::from("a"), Text::from("b")];
    let clean = Answer::from(Told { shown: shown.clone(), complaints: Vec::new() });
    let failed = Answer::from(Told { shown: Vec::new(), complaints: shown });
    assert_eq!(clean, Answer { shown: Shown::said("a\nb\n"), complaint: Text::default(), code: Exit::Clean });
    assert_eq!(failed, Answer { shown: Shown::default(), complaint: Text::from("a\nb\n"), code: Exit::Failed });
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
    let variables = Process.variables();
    assert!(variables.variable("PATH").is_some_and(|path| !path.to_string().is_empty()));
    assert_eq!(variables.variable("CONSOLE_PORTS_SURELY_UNSET"), None);
}

#[test]
fn an_argument_reads_as_the_value_it_names_and_nothing_else() {
    let named = |spoken: &str| Spoken::word(spoken).named::<Flag>();
    assert_eq!(named("--workspace"), Some(Flag::Workspace));
    assert_eq!(named("--harness"), Some(Flag::Harness));
    assert_eq!(named("--workspac"), None);
    assert_eq!(named(""), None);
}

#[test]
fn an_argument_is_a_path_and_shows_as_it_was_spoken() {
    assert_eq!(Location::from(&Spoken::word("a/b.txt")), Location::from("a/b.txt"));
    assert_eq!(Spoken::word("a/b.txt").to_string(), "a/b.txt");
}

#[test]
fn a_rehearsed_environment_answers_with_what_it_was_given() {
    let named = Variable { name: Spoken::word("CI"), value: Spoken::word("true") };
    let rehearsed = Rehearsed { variables: vec![named], input: Text::from("heard") };
    assert_eq!(rehearsed.variables().variable("CI"), Some(&Spoken::word("true")));
    assert_eq!(rehearsed.variables().variable("HOME"), None);
    assert!(rehearsed.input().is_ok_and(|heard| heard == Text::from("heard")));
}
