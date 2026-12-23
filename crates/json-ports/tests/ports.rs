use std::process::ExitCode;

use file_ports::Text;
use json_ports::{Fields, Foreign, Grammar, Json, JsonFailure, Lenient, Ours, Provenance, Raw, Switch, Unread};

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Line {
    name: Text,
    at: Text,
}

#[derive(Debug, PartialEq, Eq)]
struct Lone(char);

impl Provenance for Line {
    type Origin = Ours;
}

impl Provenance for Lone {
    type Origin = Foreign;
}

impl Grammar for Lone {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Lone, Unread> {
        text.as_ref().parse().map(Lone).map_err(|_unnumbered| Unread)
    }
}

#[test]
fn a_value_reads_back_from_the_json_it_is_written_as_compactly_or_prettily() -> Result<ExitCode, JsonFailure> {
    let line = Line { name: Text::from("a line"), at: Text::from("seven") };
    let written = Text::from(r#"{"name":"a line","at":"seven"}"#);
    let pretty = Json::Pretty.written(&line)?;
    assert_eq!(Json::Compact.written(&line)?, written);
    assert_eq!(pretty.as_ref().as_bytes().last(), Some(&b'\n'));
    assert_eq!(Json::read::<Line>(&written)?, line);
    assert_eq!(Json::read::<Line>(&pretty)?, line);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn json_that_names_no_value_of_the_read_type_is_refused_with_what_it_said() {
    let lacking = Json::read::<Line>(&Text::from(r#"{"name":"a line"}"#));
    assert!(lacking.is_err_and(|unread| unread.to_string().contains("missing field")));
    assert!(Json::read::<Line>(&Text::from("[]")).is_err());
}

#[test]
fn a_stream_of_json_values_is_read_one_value_at_a_time() -> Result<ExitCode, JsonFailure> {
    let every = |text: &str| Json::every::<Line>(&Text::from(text)).collect::<Result<Vec<Line>, JsonFailure>>();
    let [one, another] = ["one", "another"].map(|name| Line { name: Text::from(name), at: Text::from("eight") });
    let stream = r#"{"name":"one","at":"eight"}
{"name":"another","at":"eight"}
"#;
    assert_eq!(every(stream)?, [one, another]);
    assert_eq!(every("")?, []);
    assert!(every("[]").is_err());
    Ok(ExitCode::SUCCESS)
}

#[test]
fn raw_fields_keep_their_json_until_a_reader_decodes_the_field_it_wants() -> Result<ExitCode, JsonFailure> {
    let fields = Json::read::<Fields>(&Text::from(r#"{"line":{"name":"a line","at":7},"spare":2}"#))?;
    let without = Json::Compact.written(&fields.without(&Text::from("spare")))?;
    let [line, number] = [r#"{"name":"a line","at":"seven"}"#, "7"].map(|text| Json::read::<Raw>(&Text::from(text)));
    assert_eq!(without, Text::from(r#"{"line":{"name":"a line","at":7}}"#));
    assert_eq!(line?.decoded::<Line>()?, Line { name: Text::from("a line"), at: Text::from("seven") });
    assert!(number?.decoded::<Line>().is_err());
    Ok(ExitCode::SUCCESS)
}

#[test]
fn a_lenient_reading_keeps_the_value_it_knows_and_forgets_the_json_it_does_not() -> Result<ExitCode, JsonFailure> {
    let line = Line { name: Text::from("a line"), at: Text::from("seven") };
    let known = Json::read::<Lenient<Line>>(&Text::from(r#"{"name":"a line","at":"seven"}"#))?;
    let unknown = Json::read::<Lenient<Line>>(&Text::from("[1, 2]"))?;
    assert_eq!(known.read(), Some(&line));
    assert_eq!(unknown.read(), None);
    assert_eq!(Result::<Line, Unread>::from(known), Ok(line));
    assert_eq!(Result::<Line, Unread>::from(unknown), Err(Unread));
    Ok(ExitCode::SUCCESS)
}

#[test]
fn a_grammar_reads_the_text_it_knows_and_nothing_from_text_it_does_not() {
    assert_eq!(Lone::read(&Text::from("7")), Some(Lone('7')));
    assert_eq!(Lone::read(&Text::from("seven")), None);
    assert_eq!(Lone::parsed(&Text::from("seven")), Err(Unread));
}

#[test]
fn a_switch_is_on_when_the_json_said_true_and_off_when_it_said_false() -> Result<ExitCode, JsonFailure> {
    let switches = Text::from("[true,false]");
    assert_eq!(Json::read::<Vec<Switch>>(&switches)?, [Switch::On, Switch::Off]);
    assert_eq!(Json::Compact.written(&vec![Switch::On, Switch::Off])?, switches);
    Ok(ExitCode::SUCCESS)
}
