#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;
use std::process::ExitCode;
use std::str::FromStr;

use file_ports::Location;
use grammar::Spelt;
use grammar::shell::{Act, Assigned, Assignments, Directory, Reach, Unreadable};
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
    fn plain(text: &str) -> Result<String, Unreadable> {
        let acts = Act::read(text, Reach::Plain)?;
        let ended = Directory::after(text, Reach::Plain)?;
        let said = |shown: fn(&Act) -> Option<String>| acts.iter().filter_map(shown).collect::<Vec<String>>();
        let spoken = said(|act| {
            let Act::Ran(ran) = act else { return None };
            Some(format!("{ran:?}"))
        });
        let pushed = said(|act| {
            let Act::Pushed { directory } = act else { return None };
            Some(format!("{directory:?}"))
        });
        let branched = said(|act| {
            let Act::Branched { directory, branch } = act else { return None };
            Some(format!("{branch} {directory:?}"))
        });
        let edits = said(|act| {
            let Act::Edited { edit, directory } = act else { return None };
            Some(format!("{edit:?} {directory:?}"))
        });
        let named = said(|act| {
            let Act::Named(target) = act else { return None };
            Some(target.to_string())
        });
        let unruled = acts.iter().filter(|act| matches!(act, Act::Unruled(_))).count();
        let interpreted = acts.iter().filter(|act| matches!(act, Act::Interpreted(_))).count();
        let merges = acts.iter().filter(|act| matches!(act, Act::Merged(_))).count();
        Ok(format!(
            "{spoken:?} {pushed:?} {branched:?} {edits:?} {named:?} {ended:?} {unruled:?} {interpreted:?} {merges:?}"
        ))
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
    let known = Assignments::from_iter([Assigned::new("R".to_owned(), "/w".to_owned())]);
    let Directory::Changed(steps) = Directory::after("cd $R/ci; cd $N", Reach::Plain)? else {
        return Err("two steps lead to a directory".into());
    };
    let places: Vec<Option<Location>> = steps.iter().map(|step| step.resolved(&known)).collect();
    Passed::equal(&places, &vec![Some(Location::from("/w/ci")), None])
}

#[test]
fn a_program_that_ran_reads_as_the_program_and_the_verb_it_was_spoken_with() -> Result<ExitCode, Failed> {
    let acts = Act::read("gh pr view; gh pr 7; pr view", Reach::Plain)?;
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
fn a_merge_names_its_pull_and_repository_once_its_variables_are_known() {
    let named = |text: &str| -> Option<Vec<String>> {
        let Ok(acts) = Act::read(text, Reach::Plain) else { return None };
        let known = Assignments::from_iter([Assigned::new("R".to_owned(), "o/r".to_owned())]);
        let shown = |act: &Act| {
            let Act::Merged(merged) = act else { return None };
            Some(format!("{:?} {:?}", merged.numbered::<Numbered>(&known), merged.housed::<Text>(&known)))
        };
        Some(acts.iter().filter_map(shown).collect())
    };
    assert_eq!(named("gh pr merge 12 -R $R"), Some(vec!["Some(Numbered(12)) Some(Text(\"o/r\"))".to_owned()]));
    assert_eq!(named("gh pr merge $N --repo=a/b"), Some(vec!["None Some(Text(\"a/b\"))".to_owned()]));
    assert_eq!(named("gh pr merge --auto"), Some(vec!["None None".to_owned()]));
}

#[test]
fn every_grammar_reads_its_fixture_texts_as_the_golden_says() -> Result<ExitCode, Failed> {
    let texts: Texts = test_failure::cases!("tests/texts.toml")?;
    let shown: Vec<String> = Lexed("lines", &texts.lines)
        .shown(|text| {
            let Ok(lines) = Text::lined(text);
            format!("{:?}", lines.iter().map(ToString::to_string).collect::<Vec<String>>())
        })
        .chain(Lexed("shell", &texts.shell).shown(|text| format!("{:?}", Act::read(text, Reach::Plain))))
        .chain(Lexed("compound", &texts.shell).shown(|text| format!("{:?}", Act::read(text, Reach::Compound))))
        .chain(
            Lexed("plain parts", &texts.shell)
                .shown(|text| format!("{:?}", Said::plain(text).map_err(|unreadable| unreadable.to_string()))),
        )
        .collect();
    test_failure::golden!("tests/lexed.txt").checked(shown.join("\n"))
}
