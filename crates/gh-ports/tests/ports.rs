use std::process::ExitCode;

use dispatch_ports::{Printed, Ran};
use file_ports::Location;
use gh_ports::{CheckName, HeadName, PullList, PullNumber, PullState, RecentRuns, Workflow};
use machine::Called;
use newtype::Newtype;
use test_failure::{Failed, Passed};
use timer_ports::{Seconds, Wall};

const NOW: &str = "2026-12-11T00:00:00Z";

#[derive(json_derive::Foreign, Debug, PartialEq, Eq, serde::Deserialize)]
struct Answer {
    number: PullNumber,
    state: PullState,
}

#[derive(json_derive::Foreign, Debug, PartialEq, Eq, serde::Deserialize)]
struct Ended {
    #[serde(rename = "headBranch")]
    branch: HeadName,
    #[serde(rename = "workflowName")]
    workflow: Workflow,
}

#[derive(Debug)]
struct Gh;

impl Gh {
    fn heard<Asking: Called>(asking: &Asking, spoken: &str, printed: &str) -> Result<Asking::Answer, Failed> {
        let now = NOW.parse::<Wall>()?;
        let left = Seconds::from(asking.call().deadline(now).left(now));
        assert_eq!(format!("{left} {}", asking.call()), format!("60 gh {spoken} in /w"));
        Ok(Asking::read(Ok(Ran::Succeeded(Printed::new(printed.to_owned()))), now, now))
    }
}

#[test]
fn a_check_name_is_one_or_more_letters_none_of_them_a_control_character() {
    let named = |text: &str| text.parse::<CheckName>().map(|read| read.to_string()).map_err(|why| why.to_string());
    let unnamed = Err(String::from("a check name is blank or holds a control character"));
    assert_eq!(named("the whole workspace builds"), Ok(String::from("the whole workspace builds")));
    assert_eq!([named(""), named("two\nlines")], [unnamed.clone(), unnamed]);
}

#[test]
fn every_pull_gh_listed_is_read_as_the_answer_its_asker_names() -> Result<ExitCode, Failed> {
    let listed = Gh::heard(
        &PullList::<Answer>::new("o/r".parse()?, Location::from("/w")),
        "pr list --repo o/r --state all --limit 100 --json number,state,title,headRefName,body",
        r#"[{"number":851,"state":"OPEN"},{"number":850,"state":"MERGED"}]"#,
    )??;
    let read: Vec<(String, PullState)> = listed.into_iter().map(|pull| (pull.number.to_string(), pull.state)).collect();
    Passed::equal(&read, &vec![(String::from("851"), PullState::Open), (String::from("850"), PullState::Merged)])
}

#[test]
fn every_run_gh_listed_names_its_branch_and_its_workflow_known_or_other() -> Result<ExitCode, Failed> {
    let runs = Gh::heard(
        &RecentRuns::<Ended>::new("o/r".parse()?, Location::from("/w")),
        "run list --repo o/r --limit 200 --json headBranch,workflowName,attempt",
        r#"[{"headBranch":"a/b","workflowName":"ci"},{"headBranch":"a/b","workflowName":"mutants"},{"headBranch":"a/b","workflowName":"fuzz"}]"#,
    )??;
    let ended = |workflow: Workflow| Ended { branch: HeadName::new(String::from("a/b")), workflow };
    Passed::equal(runs.as_slice(), &[Workflow::Ci, Workflow::Mutants, Workflow::Other].map(ended))
}
