use std::collections::BTreeMap;
use std::process::ExitCode;

use cites::{Cites, Detail, DetailNumber, Project, PullDetails, PullNumber};
use file_ports::Location;
use grammar::Grammar;
use machine::{Answered, Commit, Fetch, Request};
use newtype::{Guarded, Newtype};
use store_ports::Value;
use test_failure::{Drawn, Failed, Passed};
use timer_ports::Wall;

test_failure::round_trips! {
    read Cites => "spec: [a-c]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?(, [d-f0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?)?";
    spelled Detail => "[a-z0-9-]{1,12}#D[1-9][0-9]{0,8}";
}

#[test]
fn a_project_is_lowercase_letters_digits_and_hyphens() -> Result<ExitCode, Failed> {
    let misnames = Drawn::of("[a-z0-9-]{0,4}[A-Z #_.][a-z0-9-]{0,4}|#D[1-9]");
    Passed::always(&Drawn::of((Drawn::of("[a-z0-9-]{1,12}"), misnames)), |(named, misnamed)| {
        let project = |text: String| Project::try_new(text).is_ok();
        Passed::equal(&[project(named), project(misnamed)], &[true, false])
    })
}

#[test]
fn a_detail_shows_the_project_and_the_number_it_was_made_from_and_names_its_project_s_spec() -> Result<ExitCode, Failed>
{
    let detail = Detail::new(Project::try_new(String::from("graph"))?, DetailNumber::new("22".parse()?));
    Passed::all([
        Passed::equal(&detail.to_string(), &String::from("graph#D22")),
        Passed::equal(&detail.spec(), &Location::from("graph.toml")),
        Passed::equal(&"D22#graph".parse::<Detail>().is_err(), &true),
        Passed::equal(&"graph#D0".parse::<Detail>().is_err(), &true),
    ])
}

#[test]
fn every_line_that_starts_with_spec_cites_the_details_it_lists() -> Result<ExitCode, Failed> {
    let cited = |text: &str| Cites::read(text).map(|cites| cites.to_string());
    let shown = |line: &str| Some(format!("spec: {line}"));
    Passed::all([
        Passed::equal(&cited("spec: tools-retirement#D1, tools#D2"), &shown("tools-retirement#D1, tools#D2")),
        Passed::equal(&cited("Fixes it.\n\nspec: a#D1\nMore.\nSpec: b#D2 (part)\n"), &shown("a#D1, b#D2 (part)")),
        Passed::equal(&cited("spec: a#D1,b#D2 c"), &shown("a#D1, b#D2")),
        Passed::equal(&cited("spec: a#D6 (part), a#D7"), &shown("a#D6 (part), a#D7")),
        Passed::equal(&cited("spec: (part) a#D6"), &shown("a#D6")),
        Passed::equal(&cited("spec: a#D6 (whole)"), &shown("a#D6")),
        Passed::equal(&cited("spec: none"), &shown("")),
        Passed::equal(&cited("spec: owner 4c371128"), &shown("")),
        Passed::equal(&cited("repair: a#D1\nthe spec: a#D1\nspec:a#D1"), &shown("")),
        Passed::equal(&cited(""), &shown("")),
    ])
}

#[test]
fn a_pull_s_cites_are_filed_as_a_row_each_and_read_back_under_their_pull() -> Result<ExitCode, Failed> {
    let at = Wall::read("2026-12-11T00:00:00Z").ok_or("the start is not a time")?;
    let pull = PullNumber::new("7".parse()?);
    let filed = "spec: a#D1, b#D2".parse::<Cites>()?.filed(pull);
    let rows: Vec<String> = filed.into_iter().map(|row| format!("{:?}", Commit::of(row))).collect();
    let held =
        |project: &str, detail: i64| vec![Value::Integer(7), Value::Text(project.to_owned()), Value::Integer(detail)];
    let stored = [Answered::Rows(vec![held("a", 1), held("b", 2)])];
    let read = Fetch::new(PullDetails).heard(&stored, at)?;
    let details = ["a#D1", "b#D2"].map(str::parse::<Detail>).into_iter().collect::<Result<Vec<Detail>, _>>()?;
    Passed::all([
        Passed::equal(&rows.len(), &2),
        Passed::equal(&rows.concat().contains(r#"[Integer(7), Text("a"), Integer(1)]"#), &true),
        Passed::equal(&rows.concat().contains(r#"[Integer(7), Text("b"), Integer(2)]"#), &true),
        Passed::equal(&read, &BTreeMap::from([(pull, details)])),
    ])
}

#[test]
fn a_detail_cited_twice_is_cited_once_and_is_a_part_when_either_says_so() -> Result<ExitCode, Failed> {
    let cites = "Spec: a#D1\nSpec: b#D2, a#D1 (part)\nSpec: b#D2, a#D1".parse::<Cites>()?;
    let listed = |details: Vec<&Detail>| details.into_iter().map(ToString::to_string).collect::<Vec<String>>();
    Passed::all([
        Passed::equal(&cites.to_string(), &String::from("spec: a#D1 (part), b#D2")),
        Passed::equal(&listed(cites.details().collect()), &vec![String::from("a#D1"), String::from("b#D2")]),
        Passed::equal(&listed(cites.completed().collect()), &vec![String::from("b#D2")]),
    ])
}
