#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;
use std::process::ExitCode;
use std::str::FromStr;

use file_ports::Location;
use grammar::Spelt;
use grammar::shell::{self, Act, Directory, Source, Unreadable, Word};
use json_derive::Foreign;
use json_ports::Text;
use logos::Logos;
use test_failure::{Failed, Passed};

#[derive(Foreign, Debug, serde::Deserialize)]
struct Texts {
    lines: Vec<String>,
    shell: Vec<String>,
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
    #[token("gh")]
    Gh,
    #[token("pr")]
    Pull,
    #[token("pr view")]
    View,
}

#[derive(Debug)]
struct Said;

impl Said {
    fn commands(text: &str) -> Result<Vec<Vec<String>>, Unreadable> {
        let worded = |word: &Word| format!("{word} {:?}", word.literal().map(ToString::to_string));
        let commands = Source::from(text).commands()?;
        Ok(commands.iter().map(|words| words.iter().map(worded).collect()).collect())
    }
}

#[derive(Debug)]
struct Lexed<'texts>(&'static str, &'texts [String]);

impl Lexed<'_> {
    fn shown(&self, read: impl Fn(&str) -> String) -> impl Iterator<Item = String> {
        self.1.iter().map(move |text| format!("{} {text:?}: {}", self.0, read(text)))
    }
}

#[test]
fn a_slice_is_spelled_as_the_value_it_names_and_as_nothing_when_that_type_refuses_it() {
    assert_eq!(Numbered::spelled("7"), Some(Numbered(7)));
    assert_eq!(Numbered::spelled("300"), None);
}

#[test]
fn the_first_line_of_a_text_is_read_without_reading_the_lines_after_it() {
    assert_eq!(Numbered::first("7\n300\n"), Some(Ok(Numbered(7))));
    assert_eq!(Numbered::first("300\n7\n").map(|read| read.is_err()), Some(true));
    assert_eq!(Numbered::first(""), None);
}

#[test]
fn a_step_leads_to_a_place_only_once_every_variable_in_it_is_known() -> Result<ExitCode, Failed> {
    let Directory::Changed(steps) = Directory::after("R=/w; cd $R/ci; cd $N")? else {
        return Err("two steps lead to a directory".into());
    };
    let places: Vec<Option<Location>> = steps.iter().map(shell::Target::resolved).collect();
    Passed::equal(&places, &vec![Some(Location::from("/w/ci")), None])
}

#[test]
fn a_program_that_ran_reads_as_the_program_and_the_verb_it_was_spoken_with() -> Result<ExitCode, Failed> {
    let acts = Act::read("gh pr view; gh pr 7; pr view")?;
    let ran = acts.iter().filter_map(|act| {
        let Act::Ran(ran) = act else { return None };
        Some((ran.program::<Spoken>(), ran.verb::<Spoken>(), ran.to_string()))
    });
    let spoken = vec![
        (Some(Spoken::Gh), Some(Spoken::View), "gh pr".to_owned()),
        (Some(Spoken::Gh), Some(Spoken::Pull), "gh pr".to_owned()),
        (Some(Spoken::Pull), None, "pr view".to_owned()),
    ];
    Passed::equal(&ran.collect::<Vec<_>>(), &spoken)
}

#[test]
fn a_word_reads_as_the_token_its_text_names_once_its_variables_are_known() -> Result<ExitCode, Failed> {
    let commands = Source::from("G=gh; $G 'pr' $N").commands()?;
    let read: Vec<Option<Spoken>> = commands.iter().flatten().map(Word::read).collect();
    Passed::equal(&read, &vec![Some(Spoken::Gh), Some(Spoken::Pull), None])
}

#[test]
fn every_grammar_reads_its_fixture_texts_as_the_golden_says() -> Result<ExitCode, Failed> {
    let texts: Texts = test_failure::cases!("tests/texts.toml")?;
    let shown: Vec<String> = Lexed("lines", &texts.lines)
        .shown(|text| {
            let Ok(lines) = Text::lined(text);
            format!("{:?}", lines.iter().map(ToString::to_string).collect::<Vec<String>>())
        })
        .chain(Lexed("acts", &texts.shell).shown(|text| format!("{:?}", Act::read(text))))
        .chain(Lexed("directory", &texts.shell).shown(|text| format!("{:?}", Directory::after(text))))
        .chain(
            Lexed("commands", &texts.shell)
                .shown(|text| format!("{:?}", Said::commands(text).map_err(|unreadable| unreadable.to_string()))),
        )
        .collect();
    test_failure::golden!("tests/lexed.txt").checked(shown.join("\n"))
}
