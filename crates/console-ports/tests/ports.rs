use std::ffi::OsString;
use std::num::ParseIntError;
use std::process::ExitCode;
use std::str::FromStr;

use console_ports::{Answer, Argument, Code, Environment, Known, Process, Shown, Variable, Variables};
use file_ports::Location;
use grammar::shell::{Act, Assignments, Reach};
use json_derive::Foreign;
use logos::Logos;
use newtype::Newtype;
use port_core::Run;
use timer_ports::Timeout;

#[test]
fn the_process_answers_with_its_arguments_and_the_answer_s_code() {
    let expected: Vec<Argument> = std::env::args_os().skip(1).map(Argument::new).collect();
    let code = Process::tell(|arguments| Answer::new(if arguments == expected { Code::Passed } else { Code::Failed }));
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(Process::tell(|_| Answer::new(Code::Failed)), ExitCode::FAILURE);
}

#[test]
fn an_argument_names_the_path_it_spells() {
    assert_eq!(Location::from(&Argument::new(OsString::from("/w/a.txt"))), Location::from("/w/a.txt"));
}

#[test]
fn an_argument_reads_as_the_value_it_spells_and_is_the_word_it_was_spoken_as() {
    let [span, count] = ["3s", "7"].map(|spoken| Argument::new(OsString::from(spoken)));
    assert_eq!([span.spelled(), count.spelled()], [Some(Timeout::new(3)), None]);
    assert_eq!([span.spelled(), count.spelled()], [None, Some(Numbered(7))]);
    assert_eq!([span.word(), count.word()], [Some(Word::Three), None]);
    assert_eq!(span.to_string(), "3s");
}

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[token("3s")]
    Three,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
struct Numbered(u8);

impl FromStr for Numbered {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Numbered, ParseIntError> {
        text.parse().map(Numbered)
    }
}

#[test]
fn a_shown_line_shows_the_text_it_was_said_with() {
    assert_eq!(Shown::said("a progress line").to_string(), "a progress line");
}

#[test]
fn an_answer_gathers_what_it_shows_and_keeps_its_complaint() {
    let answer = Answer::complained("c").showing("a").showing("b");
    let [mut out, mut err] = [Vec::new(), Vec::new()];
    assert_eq!(answer.written(&mut out, &mut err), ExitCode::FAILURE);
    assert_eq!([out, err], [b"ab".to_vec(), b"c".to_vec()]);
}

#[test]
fn the_process_says_a_line_on_standard_output_as_it_goes() {
    let run = Run::root();
    let said = run.port(Process).ask(Shown::said("a progress line"));
    let snapshot = run.finish();
    assert!(said.is_ok());
    assert_eq!(snapshot.to_string(), "console_ports::answer::boundary::Shown 1");
}

#[test]
fn the_process_reads_its_variables() {
    let variables = Process.variables();
    let named = [Known::Home, Known::Pwd, Known::Path].map(|known| variables.located(known));
    assert_eq!(named, ["HOME", "PWD", "PATH"].map(|name| std::env::var_os(name).map(Location::new)));
}

#[test]
fn fake_variables_answer_from_their_pairs_and_a_command_reads_them_as_its_assignments() {
    let variables: Variables = [Variable::new(OsString::from("PWD"), OsString::from("7"))].into_iter().collect();
    assert_eq!([Known::Pwd, Known::Home].map(|known| variables.located(known)), [Some(Location::from("7")), None]);
    let numbered = |text: &str| -> Vec<Option<Numbered>> {
        let acts = Act::read(text, Reach::Plain).into_iter().flatten();
        let merged = acts.filter_map(|act| if let Act::Merged(merged) = act { Some(merged) } else { None });
        merged.map(|pull| pull.numbered(&Assignments::from(&variables.variables()))).collect()
    };
    assert_eq!(numbered("gh pr merge $PWD"), [Some(Numbered(7))]);
    assert_eq!(numbered("gh pr merge $HOME"), [None]);
}
