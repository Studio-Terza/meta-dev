use claude_ports::{Prompt, Reply};
use dispatch_ports::Started;
use file_ports::Text;
use json_ports::{Grammar, Json};
use number_ports::Count;

#[test]
fn a_reply_lists_what_the_json_list_in_its_result_holds_whatever_prose_surrounds_it() {
    let listed = |result: &str| {
        let json = Json::Compact.written(&Text::from(result)).into_iter().next().unwrap_or_default();
        let printed = Text::new(format!(r#"{{"subtype":"success","is_error":false,"result":{json}}}"#));
        let reply = Reply::parsed(&printed).into_iter().next();
        reply.and_then(|heard| heard.listed::<Count>().into_iter().next())
    };
    let numbers = |numbers: [usize; 2]| Some(numbers.map(Count::new).to_vec());
    assert_eq!(listed("[1, 2]"), numbers([1, 2]));
    assert_eq!(listed("Here:\n```json\n[3, 4]\n```"), numbers([3, 4]));
    assert_eq!(listed("[]"), Some(vec![]));
    assert_eq!(["", "none", "[1", "1]", "] [", "[one]"].map(listed), [(); 6].map(|()| None));
}

#[test]
fn a_run_that_errored_said_nothing_or_printed_no_result_replies_with_why() {
    let refused = |printed: &str| Reply::parsed(&Text::from(printed)).map(|_reply| ()).map_err(|why| why.to_string());
    let errored = Err("claude's result is an error".to_owned());
    let unsucceeded = Err("claude's result is not a success".to_owned());
    assert_eq!(refused(r#"{"subtype":"success","is_error":true,"result":"[1]"}"#), errored);
    assert_eq!(refused(r#"{"subtype":"success"}"#), unsucceeded);
    assert_eq!(refused(r#"{"subtype":"error_during_execution","result":"[1]"}"#), unsucceeded);
    assert_eq!(refused("not the result json"), Err("claude's output is not its JSON result".to_owned()));
}

#[test]
fn a_text_past_what_the_model_can_read_takes_one_call_more() {
    let calls = |letters: usize| Prompt::calls(&Text::new("a".repeat(letters)));
    let counted = [1, 2_000_000, 2_000_001].map(|letters| calls(letters).map_err(|unread| unread.to_string()));
    assert_eq!(counted, [1, 1, 2].map(|made| Ok(Count::new(made))));
}

#[test]
fn a_process_id_reads_back_from_the_line_a_started_process_printed() {
    let read = |printed: &str| Started::read(&Text::from(printed)).map(|started| started.to_string());
    assert_eq!(read("11"), Some(String::from("11")));
    assert_eq!(read("0"), None);
}
