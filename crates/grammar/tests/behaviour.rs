#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;

use grammar::Whole;
use grammar::lines::{Fields, KeptLines, Lines};
use grammar::shell::{Plain, Ran, Reach, Target, Unreadable};
use test_failure::Failed;

#[derive(Debug, serde::Deserialize)]
struct Texts {
    lines: Vec<String>,
    shell: Vec<String>,
}

#[derive(Debug)]
struct Said;

impl Said {
    fn plain(plain: &Plain) -> String {
        let spoken: Vec<String> = plain.ran().iter().map(Said::ran).collect();
        let pushed: Vec<String> = plain.pushes().iter().map(|pushed| format!("{:?}", pushed.directory())).collect();
        let branched: Vec<String> = plain
            .branched()
            .iter()
            .map(|branched| format!("{} {:?}", branched.branch(), branched.directory()))
            .collect();
        let edits: Vec<String> =
            plain.edits().iter().map(|edited| format!("{:?} {:?}", edited.edit(), edited.directory())).collect();
        let named: Vec<&str> = plain.named().iter().map(Target::text).collect();
        format!(
            "{spoken:?} {pushed:?} {branched:?} {edits:?} {named:?} {:?} {:?} {:?} {:?}",
            plain.ended(),
            plain.unruled().len(),
            plain.interpreted().len(),
            plain.merges().len()
        )
    }

    fn ran(ran: &Ran) -> String {
        format!("{} {:?}", ran.program(), ran.spoken())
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
fn every_grammar_reads_its_fixture_texts_as_the_golden_says() -> Result<ExitCode, Failed> {
    let texts: Texts = test_failure::cases!("tests/texts.toml")?;
    let shown: Vec<String> = Lexed("lines", &texts.lines)
        .shown(|text| {
            let lines: Vec<String> = Lines::from(text).into_iter().collect();
            let kept: Vec<String> = KeptLines::from(text).into_iter().collect();
            let fields: Vec<Vec<String>> =
                lines.iter().map(|line| Fields::from(line.as_str()).as_ref().to_vec()).collect();
            format!("{lines:?} {kept:?} {fields:?}")
        })
        .chain(Lexed("shell", &texts.shell).shown(|text| format!("{:?}", Plain::read(text, Reach::Plain))))
        .chain(Lexed("compound", &texts.shell).shown(|text| format!("{:?}", Plain::read(text, Reach::Compound))))
        .chain(Lexed("plain parts", &texts.shell).shown(|text| {
            let read = Plain::read(text, Reach::Plain);
            format!("{:?}", read.as_ref().map(Said::plain).map_err(Unreadable::span))
        }))
        .collect();
    test_failure::golden!("tests/lexed.txt").checked(shown.join("\n"))
}
