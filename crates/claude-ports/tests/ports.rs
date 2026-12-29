use claude_ports::{Listed, Opened, Session};
use dispatch_ports::Started;
use file_ports::Location;
use json_ports::{Grammar, Listing};
use machine::{Asked, Request};
use newtype::{Guarded, Newtype};
use timer_ports::{Timeout, Wall};
use transcript_ports::SessionId;

const LISTED: &str = r#"{"subtype":"success","structured_output":{"listed":["o1","o2"]}}"#;

#[test]
fn a_list_is_the_structured_output_of_a_run_that_succeeded_and_was_not_an_error() {
    let read = |printed: &str| Listed::<String>::listed(printed).map_err(|why| why.to_string());
    assert_eq!(read(LISTED), Ok(vec![String::from("o1"), String::from("o2")]));
    let empty = r#"{"subtype":"success","is_error":false,"structured_output":{"listed":[]}}"#;
    assert_eq!(read(empty), Ok(Vec::new()));
}

#[test]
fn a_run_that_errored_said_nothing_or_printed_no_list_replies_with_why() {
    let heard = |printed: &str| Listed::<String>::listed(printed).map_err(|why| why.to_string());
    let errored = Err(String::from("claude's result is an error"));
    let unsucceeded = Err(String::from("claude's result is not a success"));
    let unlisted = Err(String::from("claude's result holds no list in the asked schema"));
    let malformed = Err(String::from("claude's output is not its JSON result"));
    let listing = r#""structured_output":{"listed":["o1"]}"#;
    assert_eq!(heard(&format!(r#"{{"subtype":"success","is_error":true,{listing}}}"#)), errored);
    assert_eq!(heard(&format!(r#"{{"subtype":"error_during_execution",{listing}}}"#)), unsucceeded);
    assert_eq!(heard(r#"{"subtype":"success","result":"[\"o1\"]"}"#), unlisted);
    assert_eq!(heard(r#"{"subtype":"success","structured_output":{"listed":[1]}}"#), malformed);
    assert_eq!(heard("not the result json"), malformed);
}

#[test]
fn a_session_opens_afresh_or_resumes_under_the_id_it_is_given() {
    let opening = |open: fn(SessionId) -> Opened| -> Option<Vec<String>> {
        let session = SessionId::try_new(String::from("s1")).into_iter().next()?;
        let here = Location::from("/w");
        let asking = Session::new(&"go on", open(session), &Location::from("brief.md"), Timeout::new(60), &here);
        let asked = asking.asked(Wall::read("2026-12-11T00:00:00Z")?).into_iter().next()?;
        let Asked::Ran(calls) = asked else { return None };
        let command = calls.first()?.command();
        Some(command.get_args().take(3).map(|word| word.to_string_lossy().into_owned()).collect())
    };
    let words = |said: [&str; 3]| Some(said.map(String::from).to_vec());
    assert_eq!(opening(Opened::Fresh), words(["-p", "--session-id", "s1"]));
    assert_eq!(opening(Opened::Resumed), words(["-p", "--resume", "s1"]));
}

#[test]
fn a_process_id_reads_back_from_the_line_a_started_process_printed() {
    assert_eq!(Started::read("11").map(|started| started.to_string()), Some(String::from("11")));
    assert!(Started::read("0").is_none());
}
