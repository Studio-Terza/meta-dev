use claude_ports::Reply;
use dispatch_ports::Started;
use file_ports::Text;
use json_ports::Grammar;

struct Printed;

impl Printed {
    const RESULT: &'static str = r#"{"subtype":"success","result":"the reply claude printed"}"#;

    fn read(printed: &Text) -> Text {
        match Reply::parsed(printed) {
            Ok(reply) => reply.said(|said| Text::told(&format_args!("said: {said}"))),
            Err(why) => Text::told(&format_args!("refused: {why}")),
        }
    }
}

#[test]
fn a_reply_is_the_result_of_a_run_that_succeeded_and_was_not_an_error() {
    let read = |printed: &str| Printed::read(&Text::from(printed));
    assert_eq!(read(Printed::RESULT), Text::from("said: the reply claude printed"));
    assert_eq!(read(r#"{"subtype":"success","is_error":false,"result":""}"#), Text::from("said: "));
}

#[test]
fn a_run_that_errored_said_nothing_or_printed_no_result_replies_with_why() {
    let read = |printed: &str| Printed::read(&Text::from(printed));
    let errored = Text::from("refused: claude's result is an error");
    let unsucceeded = Text::from("refused: claude's result is not a success");
    assert_eq!(read(r#"{"subtype":"success","is_error":true,"result":"said"}"#), errored);
    assert_eq!(read(r#"{"subtype":"success"}"#), unsucceeded);
    assert_eq!(read(r#"{"subtype":"error_during_execution","result":"said"}"#), unsucceeded);
    assert_eq!(read("not the result json"), Text::from("refused: claude's output is not its JSON result"));
}

#[test]
fn a_process_id_reads_back_from_the_line_a_started_process_printed() {
    let read = |printed: &str| Started::read(&Text::from(printed)).map(|started| started.to_string());
    assert_eq!(read("11"), Some(String::from("11")));
    assert_eq!(read("0"), None);
}
