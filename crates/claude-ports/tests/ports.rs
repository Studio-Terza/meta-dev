use claude_ports::Reply;
use dispatch_ports::Started;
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
fn a_process_id_reads_back_from_the_line_a_started_process_printed() {
    assert_eq!(Started::read("11").map(|started| started.pid().to_string()), Some(String::from("11")));
    assert!(Started::read("0").is_none());
}
