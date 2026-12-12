use claude_ports::Reply;
use claude_ports::running::Running;
use dispatch_ports::{Complained, Printed, Ran, Started};
use json_ports::Grammar;

const RESULT: &str = r#"{"subtype":"success","result":"the reply claude printed"}"#;

#[test]
fn a_reply_is_the_result_of_a_run_that_succeeded_and_was_not_an_error() {
    let read = Reply::read(RESULT);
    assert_eq!(read.as_ref().map(AsRef::<str>::as_ref), Some("the reply claude printed"));
    assert!(Reply::read(r#"{"subtype":"success","is_error":false,"result":""}"#).is_some());
}

#[test]
fn a_run_that_errored_said_nothing_or_printed_no_result_replies_with_why() {
    let unread = |printed: &str| {
        Reply::parsed(printed).map(|reply| AsRef::<str>::as_ref(&reply).to_owned()).map_err(|why| why.to_string())
    };
    let errored = Err(String::from("claude's result is an error"));
    let unsucceeded = Err(String::from("claude's result is not a success"));
    assert_eq!(unread(r#"{"subtype":"success","is_error":true,"result":"said"}"#), errored);
    assert_eq!(unread(r#"{"subtype":"success"}"#), unsucceeded);
    assert_eq!(unread(r#"{"subtype":"error_during_execution","result":"said"}"#), unsucceeded);
    assert_eq!(unread("not the result json"), Err(String::from("claude's output is not its JSON result")));
    assert_eq!(unread(RESULT), Ok(String::from("the reply claude printed")));
}

#[test]
fn the_processes_running_are_the_ones_pgrep_printed_a_line_for() {
    let spelled = |ran: Option<Ran>| {
        Running::seen(ran)
            .map(|running| running.pids().iter().map(ToString::to_string).collect::<Vec<String>>())
            .map_err(|unseen| unseen.to_string())
    };
    let printed = |said: &str| Some(Ran::Succeeded(Printed::new(String::from(said))));
    assert_eq!(spelled(printed("11\n12\n")), Ok(vec![String::from("11"), String::from("12")]));
    assert_eq!(spelled(printed("11")), Ok(vec![String::from("11")]));
    assert_eq!(spelled(printed("")), Ok(Vec::new()));
    assert!(spelled(printed("not a process id")).is_err());
}

#[test]
fn a_pgrep_that_matched_nothing_sees_no_process_and_one_that_failed_says_why() {
    let failed = |printed: &str, complained: &str| {
        let said = Ran::Failed(Printed::new(String::from(printed)), Complained::new(String::from(complained)));
        Running::seen(Some(said)).map(|running| running.pids().len()).map_err(|unseen| unseen.to_string())
    };
    let unrun = |ran| Running::seen(ran).map(|running| running.pids().len()).map_err(|unseen| unseen.to_string());
    assert_eq!(failed("", ""), Ok(0));
    assert_eq!(failed("said", "badly"), Err(String::from("pgrep failed: saidbadly")));
    assert_eq!(unrun(Some(Ran::Overdue)), Err(String::from("pgrep did not answer")));
    assert_eq!(unrun(None), Err(String::from("pgrep did not answer")));
}

#[test]
fn a_process_id_reads_back_from_the_line_a_started_process_printed() {
    assert_eq!(Started::read("11").map(|started| started.pid().to_string()), Some(String::from("11")));
    assert!(Started::read("0").is_none());
}
