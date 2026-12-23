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

impl Line {
    const WRITTEN: &'static str = r#"{"name":"a line","at":"seven"}"#;

    fn said() -> Line {
        Line { name: Text::from("a line"), at: Text::from("seven") }
    }

    fn read(text: &Text) -> Result<Line, JsonFailure> {
        Json::read(text)
    }
}

#[test]
fn a_value_reads_back_from_the_json_it_is_written_as_compactly_or_prettily() {
    let written = Json::Compact.written(&Line::said()).map_err(|unwritten| unwritten.to_string());
    let pretty = Json::Pretty.written(&Line::said());
    assert_eq!(written, Ok(Text::from(Line::WRITTEN)));
    assert!(pretty.as_ref().is_ok_and(|shown| matches!(shown.as_ref().as_bytes(), [.., b'\n'])));
    assert!(Line::read(&Text::from(Line::WRITTEN)).is_ok_and(|read| read == Line::said()));
    assert!(pretty.and_then(|shown| Line::read(&shown)).is_ok_and(|read| read == Line::said()));
}

#[test]
fn json_that_names_no_value_of_the_read_type_is_refused_with_what_it_said() {
    let lacking = Line::read(&Text::from(r#"{"name":"a line"}"#));
    assert!(lacking.is_err_and(|unread| unread.to_string().contains("missing field")));
    assert!(Line::read(&Text::from("[]")).is_err());
}

#[test]
fn a_stream_of_json_values_is_read_one_value_at_a_time() {
    let stream = format!("{}\n{}\n", Line::WRITTEN, r#"{"name":"another","at":"eight"}"#);
    let every = |text: &str| {
        Json::every::<Line>(&Text::from(text))
            .map(|read| read.map_err(|unread| unread.to_string()))
            .collect::<Result<Vec<Line>, String>>()
    };
    let another = Line { name: Text::from("another"), at: Text::from("eight") };
    assert_eq!(every(&stream), Ok(vec![Line::said(), another]));
    assert_eq!(every(""), Ok(Vec::new()));
    assert!(every("[]").is_err());
}

#[test]
fn raw_fields_keep_their_json_until_a_reader_decodes_the_field_it_wants() {
    let read = Json::read::<Fields>(&Text::from(r#"{"line":{"name":"a line","at":7},"spare":2}"#));
    let written = read.and_then(|fields| Json::Compact.written(&fields.without(&Text::from("spare"))));
    assert_eq!(written.map_err(|unread| unread.to_string()), Ok(Text::from(r#"{"line":{"name":"a line","at":7}}"#)));
    let raw = Json::read::<Raw>(&Text::from(Line::WRITTEN));
    let decoded = raw.and_then(|held| held.decoded::<Line>()).map_err(|unread| unread.to_string());
    assert_eq!(decoded, Ok(Line::said()));
    assert!(Json::read::<Raw>(&Text::from("7")).is_ok_and(|held| held.decoded::<Line>().is_err()));
}

#[test]
fn a_lenient_reading_keeps_the_value_it_knows_and_forgets_the_json_it_does_not() {
    let read = |text: &str| Json::read::<Lenient<Line>>(&Text::from(text)).map_err(|unread| unread.to_string());
    let known = read(Line::WRITTEN);
    let unknown = read("[1, 2]");
    assert_eq!(known.as_ref().map(|lenient| lenient.read().cloned()), Ok(Some(Line::said())));
    assert_eq!(unknown.as_ref().map(|lenient| lenient.read().cloned()), Ok(None));
    assert_eq!(known.map(Result::<Line, Unread>::from), Ok(Ok(Line::said())));
    assert_eq!(unknown.map(Result::<Line, Unread>::from), Ok(Err(Unread)));
}

#[test]
fn a_grammar_reads_the_text_it_knows_and_nothing_from_text_it_does_not() {
    assert_eq!(Lone::read(&Text::from("7")), Some(Lone('7')));
    assert_eq!(Lone::read(&Text::from("seven")), None);
    assert_eq!(Lone::parsed(&Text::from("seven")), Err(Unread));
}

#[test]
fn a_switch_is_on_when_the_json_said_true_and_off_when_it_said_false() {
    let read = |text: &str| Json::read::<Switch>(&Text::from(text)).map_err(|unread| unread.to_string());
    assert_eq!(read("true"), Ok(Switch::On));
    assert_eq!(read("false"), Ok(Switch::Off));
    let written = Json::Compact.written(&vec![Switch::On, Switch::Off]).map_err(|unwritten| unwritten.to_string());
    assert_eq!(written, Ok(Text::from("[true,false]")));
}
