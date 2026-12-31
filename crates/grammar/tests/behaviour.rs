#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;
use std::process::ExitCode;
use std::str::FromStr;

use grammar::Spelt;
use grammar::shell::{Source, Word};
use json_derive::Foreign;
use logos::Logos;
use test_failure::Failed;

#[derive(Foreign, Debug, serde::Deserialize)]
struct Texts {
    shell: Vec<Source>,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
struct Numbered(u8);

impl FromStr for Numbered {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Numbered, ParseIntError> {
        text.parse().map(Numbered)
    }
}

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Spoken {
    #[token("/w/run")]
    Run,
}

#[test]
fn a_slice_is_spelled_as_the_value_it_names_and_as_nothing_when_that_type_refuses_it() {
    assert_eq!(Numbered::spelled("7"), Some(Numbered(7)));
    assert_eq!(Numbered::spelled("300"), None);
}

#[test]
fn a_text_is_read_a_line_at_a_time_and_its_first_line_without_those_after_it() {
    assert_eq!(Numbered::lined("7\n8"), Ok(vec![Numbered(7), Numbered(8)]));
    assert!(Numbered::lined("7\n\n8").is_err());
    assert_eq!(Numbered::first("7\n300\n"), Some(Ok(Numbered(7))));
    assert_eq!(Numbered::first("300\n7\n").map(|read| read.is_err()), Some(true));
    assert_eq!(Numbered::first(""), None);
}

#[test]
fn every_command_reads_as_the_words_its_golden_says() -> Result<ExitCode, Failed> {
    let texts: Texts = test_failure::cases!("tests/texts.toml")?;
    let worded = |word: &Word| format!("  {word:?} {:?} {:?}\n", word.literal().is_some(), word.read::<Spoken>());
    let shown = texts.shell.iter().map(|text| {
        let read = match text.commands() {
            Ok(commands) => commands.iter().map(|words| words.iter().map(worded).collect::<String>()).collect(),
            Err(unreadable) => vec![format!("  {unreadable:?}\n")],
        };
        format!("{text:?}\n{}", read.join("  ;\n"))
    });
    test_failure::golden!("tests/lexed.txt").checked(shown.collect::<String>())
}
