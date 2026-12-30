#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;

use grammar::Whole;
use grammar::lines::Lines;
use grammar::shell::{Act, Directory, Reach, Unreadable};
use test_failure::{Failed, Passed};

#[derive(Debug, serde::Deserialize)]
struct Texts {
    lines: Vec<String>,
    shell: Vec<String>,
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
    assert_eq!(Whole::spelled::<u8>("7"), Some(7));
    assert_eq!(Whole::spelled::<u8>("300"), None);
}

#[test]
fn a_program_that_ran_reads_as_the_program_and_the_verb_it_was_spoken_with() -> Result<ExitCode, Failed> {
    let acts = Act::read("echo 7 8", Reach::Plain)?;
    let ran = acts.iter().filter_map(|act| {
        let Act::Ran(ran) = act else { return None };
        Some((ran.program::<String>(), ran.verb::<String>(), ran.verb::<u8>(), ran.to_string()))
    });
    let spoken = (Some("echo".to_owned()), Some("7 8".to_owned()), Some(7), "echo 7".to_owned());
    Passed::equal(&ran.collect::<Vec<_>>(), &vec![spoken])
}

#[test]
fn a_merge_names_its_pull_and_repository_once_its_variables_are_known() {
    let named = |text: &str| -> Option<Vec<String>> {
        let Ok(acts) = Act::read(text, Reach::Plain) else { return None };
        let known = |name: &str| (name == "R").then(|| "o/r".to_owned());
        let shown = |act: &Act| {
            let Act::Merged(merged) = act else { return None };
            Some(format!("{:?} {:?}", merged.numbered::<u8>(known), merged.housed::<String>(known)))
        };
        Some(acts.iter().filter_map(shown).collect())
    };
    assert_eq!(named("gh pr merge 12 -R $R"), Some(vec!["Some(12) Some(\"o/r\")".to_owned()]));
    assert_eq!(named("gh pr merge $N --repo=a/b"), Some(vec!["None Some(\"a/b\")".to_owned()]));
    assert_eq!(named("gh pr merge --auto"), Some(vec!["None None".to_owned()]));
}

#[test]
fn every_grammar_reads_its_fixture_texts_as_the_golden_says() -> Result<ExitCode, Failed> {
    let texts: Texts = test_failure::cases!("tests/texts.toml")?;
    let shown: Vec<String> = Lexed("lines", &texts.lines)
        .shown(|text| {
            let (lines, kept) = (Lines::of(text), Lines::kept(text));
            let fields: Vec<Vec<String>> = lines.iter().map(|line| Lines::fields(line)).collect();
            format!("{lines:?} {kept:?} {fields:?}")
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
