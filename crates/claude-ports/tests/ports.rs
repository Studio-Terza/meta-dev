use claude_ports::Listed;
use json_ports::Listing;
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype, Serialize};

const LISTED: &str = r#"{"subtype":"success","structured_output":{"listed":["o1","o2"]}}"#;

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Said(String);

impl Said {
    fn heard(printed: &str) -> Result<Vec<Said>, Said> {
        Listed::<Said>::listed(printed).map_err(|why| Said(why.to_string()))
    }
}

#[test]
fn a_list_is_the_structured_output_of_a_run_that_succeeded_and_was_not_an_error() {
    let read = |printed: &str| Said::heard(printed);
    assert_eq!(read(LISTED), Ok(["o1", "o2"].map(|said| Said::new(String::from(said))).to_vec()));
    let empty = r#"{"subtype":"success","is_error":false,"structured_output":{"listed":[]}}"#;
    assert_eq!(read(empty), Ok(Vec::new()));
}

#[test]
fn a_run_that_errored_said_nothing_or_printed_no_list_replies_with_why() {
    let heard = |printed: &str| Said::heard(printed);
    let why = |said: &str| Err(Said::new(String::from(said)));
    let errored = why("claude's result is an error");
    let unsucceeded = why("claude's result is not a success");
    let unlisted = why("claude's result holds no list in the asked schema");
    let malformed = why("claude's output is not its JSON result");
    let listing = r#""structured_output":{"listed":["o1"]}"#;
    assert_eq!(heard(&format!(r#"{{"subtype":"success","is_error":true,{listing}}}"#)), errored);
    assert_eq!(heard(&format!(r#"{{"subtype":"error_during_execution",{listing}}}"#)), unsucceeded);
    assert_eq!(heard(r#"{"subtype":"success","result":"[\"o1\"]"}"#), unlisted);
    assert_eq!(heard(r#"{"subtype":"success","structured_output":{"listed":[1]}}"#), malformed);
    assert_eq!(heard("not the result json"), malformed);
}
