use std::ffi::OsString;
use std::io;
use std::num::ParseIntError;
use std::process::ExitCode;
use std::str::FromStr;

use console_ports::{Answer, Argument, Code, Environment, Known, Process, Shown};
use file_ports::Location;
use json_derive::Foreign;
use logos::Logos;
use newtype::Newtype;
use test_failure::{Failed, Passed};
use timer_ports::Timeout;

#[test]
fn the_process_answers_with_its_arguments_and_the_answer_s_code() -> Result<ExitCode, Failed> {
    let expected: Vec<Argument> = std::env::args_os().skip(1).map(Argument::new).collect();
    let told = |code: Code| Ok::<Answer, &str>(Answer::new(code));
    let passed = Process::tell(|arguments| told(if arguments == expected { Code::Passed } else { Code::Failed }))?;
    let failed = Process::tell(|_| told(Code::Failed))?;
    Passed::equal(&[passed, failed], &[ExitCode::SUCCESS, ExitCode::FAILURE])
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
fn an_answer_gathers_what_it_shows_and_keeps_its_complaint_and_a_failure_complains() -> Result<ExitCode, Failed> {
    let written = |answer: Answer| -> io::Result<(ExitCode, [Vec<u8>; 2])> {
        let [mut out, mut err] = [Vec::new(), Vec::new()];
        Ok((answer.written(&mut out, &mut err)?, [out, err]))
    };
    let gathered = written(Answer::complained("c").showing("a").showing("b"))?;
    let refused = written(Answer::answered(Err("no")))?;
    let shown = written(Answer::answered(Ok::<Answer, &str>(Answer::from(Shown::said("a")))))?;
    Passed::all([
        Passed::equal(&gathered, &(ExitCode::FAILURE, [b"ab".to_vec(), b"c".to_vec()])),
        Passed::equal(&refused, &(ExitCode::FAILURE, [Vec::new(), b"no\n".to_vec()])),
        Passed::equal(&shown, &(ExitCode::SUCCESS, [b"a".to_vec(), Vec::new()])),
    ])
}

#[test]
fn the_process_reads_its_variables() {
    let variables = Process.variables();
    let named = [Known::Home, Known::Pwd, Known::Path].map(|known| variables.located(known));
    assert_eq!(named, ["HOME", "PWD", "PATH"].map(|name| std::env::var_os(name).map(Location::new)));
}
