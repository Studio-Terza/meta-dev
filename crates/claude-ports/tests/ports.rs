use claude_ports::Listed;
use dispatch_ports::Started;
use json_ports::Grammar;

const LISTED: &str = r#"{"subtype":"success","structured_output":{"listed":["o1","o2"]}}"#;

#[test]
fn a_list_is_the_structured_output_of_a_run_that_succeeded_and_was_not_an_error() {
    let read =
        |printed: &str| Listed::<String>::read(printed).map(|listed| listed.into_iter().collect::<Vec<String>>());
    assert_eq!(read(LISTED), Some(vec![String::from("o1"), String::from("o2")]));
    let empty = r#"{"subtype":"success","is_error":false,"structured_output":{"listed":[]}}"#;
    assert_eq!(read(empty), Some(Vec::new()));
}

#[test]
fn a_run_that_errored_said_nothing_or_printed_no_list_replies_with_why() {
    let heard = |printed: &str| {
        Listed::<String>::parsed(printed)
            .map(|listed| listed.into_iter().collect::<Vec<String>>())
            .map_err(|why| why.to_string())
    };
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
fn a_process_id_reads_back_from_the_line_a_started_process_printed() {
    assert_eq!(Started::read("11").map(|started| started.pid().to_string()), Some(String::from("11")));
    assert!(Started::read("0").is_none());
}
