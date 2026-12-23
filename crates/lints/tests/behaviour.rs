use std::collections::{BTreeMap, BTreeSet};

use claims::Line;
use file_ports::{Joint, Location, Text};
use graph::Program;
use lints::{Findings, Judge, Rule};
use number_ports::Ordinal;
use syntax::{Read, Reader};
use test_failure::{Exit, Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;
use workspace::{Holding, Tree, Workspace};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("cases.toml")]
struct Judging {
    packages: BTreeMap<Location, Text>,
    cases: Vec<Case>,
    listed: Listed,
}

#[derive(Debug, serde::Deserialize)]
struct Case {
    files: BTreeMap<Location, Text>,
    flagged: BTreeMap<Rule, BTreeMap<Location, BTreeSet<Line>>>,
}

#[derive(Debug, serde::Deserialize)]
struct Listed {
    files: BTreeMap<Location, Text>,
    places: Vec<Vec<Text>>,
    rules: BTreeSet<Rule>,
}

impl Judging {
    fn found(&self, files: &BTreeMap<Location, Text>) -> Result<Findings, Failed> {
        let at = Location::default();
        let held = self.packages.iter().chain(files).map(|(path, text)| (path.clone(), text.clone()));
        let tree = Tree::of(&Holding::from(held.collect::<BTreeMap<Location, Text>>()), &at, &at)?;
        let Workspace { packages, roots } = Workspace::found(&tree)?;
        let Read { heard, unreached, .. } = Reader::new(&tree).read(roots);
        Ok(Judge::found(&Program::of(heard, unreached), &packages))
    }

    fn flagged(&self, case: &Case, rule: Rule) -> Result<BTreeMap<Location, BTreeSet<Line>>, Failed> {
        let findings = self.found(&case.files)?;
        let texts: BTreeMap<&Location, &Text> = self.packages.iter().chain(&case.files).collect();
        let placed = texts.into_iter().map(|(path, text)| {
            let lines = Ordinal::every().map(Line::new).zip(Joint::Rows.within(text)).map(|(line, _ended)| line);
            let found = lines.filter(|line| findings.flagging(path, Some(&[*line..=*line])).contains(&rule));
            (path.clone(), found.collect::<BTreeSet<Line>>())
        });
        Ok(placed.filter(|(_path, lines)| lines.first().is_some()).collect())
    }
}

#[test]
fn a_rule_flags_the_lines_that_break_it_and_no_others() -> Result<Exit, Failed> {
    let judging = Judging::configured()?;
    Passed::all(judging.cases.iter().flat_map(|case| {
        let judged = case.flagged.iter();
        judged
            .map(|(rule, expected)| Passed::equal(&(*rule, judging.flagged(case, *rule)?), &(*rule, expected.clone())))
    }))
}

#[test]
fn findings_are_told_by_rule_and_flag_every_line_of_a_place() -> Result<Exit, Failed> {
    let judging = Judging::configured()?;
    let Listed { files, places, rules } = &judging.listed;
    let findings = judging.found(files)?;
    let lines: Vec<Vec<Text>> = findings.lines().iter().map(Text::segments).collect();
    let told = places
        .iter()
        .map(|place| Passed::found(lines.iter().find(|line| line.get(..place.len()) == Some(place.as_slice()))));
    let missed = || files.keys().map(|path| rules.difference(&findings.flagging(path, None)).copied().collect());
    Passed::all(told.chain(missed().map(|missing: BTreeSet<Rule>| Passed::equal(&missing, &BTreeSet::new()))))
}
