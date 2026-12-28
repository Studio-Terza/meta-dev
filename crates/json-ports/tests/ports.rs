use std::collections::BTreeMap;

use json_ports::{
    Fields, Foreign, Grammar, Json, JsonFailure, Lenient, Ours, Provenance, Raw, Schema, Shaped, Switch, Unread,
};

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Line {
    name: String,
    at: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct Numbered(u32);

impl Provenance for Line {
    type Origin = Ours;
}

impl Provenance for Numbered {
    type Origin = Foreign;
}

impl Grammar for Numbered {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Numbered, Unread> {
        text.parse().map(Numbered).map_err(|_unnumbered| Unread)
    }
}

impl Line {
    const WRITTEN: &'static str = r#"{"name":"a line","at":7}"#;

    fn said() -> Line {
        Line { name: String::from("a line"), at: 7 }
    }
}

#[test]
fn a_value_reads_back_from_the_json_it_is_written_as_compactly_or_prettily() {
    let read = |text: &str| Json::read::<Line>(text).map_err(|unread| unread.to_string());
    let written = Json::Compact.written(&Line::said()).map_err(|unwritten| unwritten.to_string());
    let pretty = Json::Pretty.written(&Line::said()).map_err(|unwritten| unwritten.to_string());
    assert_eq!(written.as_deref(), Ok(Line::WRITTEN));
    assert!(pretty.as_deref().is_ok_and(|shown| shown.contains('\n') && shown.len() > Line::WRITTEN.len()));
    assert_eq!(read(Line::WRITTEN), Ok(Line::said()));
    assert_eq!(pretty.and_then(|shown| read(&shown)), Ok(Line::said()));
}

#[test]
fn a_schema_shows_as_the_json_schema_of_its_type_with_every_property_required() {
    let words = vec![String::from("ideal"), String::from("high")];
    let shown = Schema::object(BTreeMap::from([
        ("level", Schema::Word { words }),
        ("quotes", Vec::<usize>::schema()),
        ("text", String::schema()),
        ("under", Option::<u32>::schema()),
    ]));
    let properties = [
        r#""level":{"enum":["ideal","high"]}"#,
        r#""quotes":{"type":"array","items":{"type":"integer"}}"#,
        r#""text":{"type":"string"}"#,
        r#""under":{"anyOf":[{"type":"integer"},{"type":"null"}]}"#,
    ];
    let required = r#"["level","quotes","text","under"]"#;
    let expected = format!(r#"{{"type":"object","properties":{{{}}},"required":{required}}}"#, properties.join(","));
    assert_eq!(shown.to_string(), expected);
}

#[test]
fn json_that_names_no_value_of_the_read_type_is_refused_with_what_it_said() {
    assert!(Json::read::<Line>(r#"{"name":"a line"}"#).is_err());
    assert!(Json::read::<Line>("[]").is_err());
    assert_eq!(JsonFailure::unread("nothing stands here").to_string(), "nothing stands here");
}

#[test]
fn a_stream_of_json_values_is_read_one_value_at_a_time() {
    let stream = format!("{}\n{}\n", Line::WRITTEN, r#"{"name":"another","at":8}"#);
    let every = |text: &str| {
        Json::every::<Line>(text)
            .map(|read| read.map_err(|unread| unread.to_string()))
            .collect::<Result<Vec<Line>, String>>()
    };
    let another = Line { name: String::from("another"), at: 8 };
    assert_eq!(every(&stream), Ok(vec![Line::said(), another]));
    assert_eq!(Json::first::<Line>(&stream).map(|read| read.is_ok()), Some(true));
    assert_eq!(every(""), Ok(Vec::new()));
    assert!(Json::first::<Line>("").is_none());
    assert_eq!(Json::first::<Line>("[]").map(|read| read.is_err()), Some(true));
}

#[test]
fn raw_fields_keep_their_json_until_a_reader_decodes_the_field_it_wants() {
    let read = Json::read::<Fields>(r#"{"line":{"name":"a line","at":7},"spare":2}"#);
    let written = read.and_then(|fields| Json::Compact.written(&fields.without("spare")));
    assert_eq!(
        written.as_deref().map_err(std::string::ToString::to_string),
        Ok(r#"{"line":{"name":"a line","at":7}}"#)
    );
    let raw = Json::read::<Raw>(Line::WRITTEN);
    let decoded = raw.and_then(|held| held.decoded::<Line>()).map_err(|unread| unread.to_string());
    assert_eq!(decoded, Ok(Line::said()));
    assert!(Json::read::<Raw>("7").is_ok_and(|held| held.decoded::<Line>().is_err()));
}

#[test]
fn a_lenient_reading_keeps_the_value_it_knows_and_forgets_the_json_it_does_not() {
    let read = |text: &str| Json::read::<Lenient<Line>>(text).map_err(|unread| unread.to_string());
    let known = read(Line::WRITTEN);
    let unknown = read("[1, 2]");
    assert_eq!(known.as_ref().map(|lenient| lenient.read().cloned()), Ok(Some(Line::said())));
    assert_eq!(unknown.as_ref().map(|lenient| lenient.read().cloned()), Ok(None));
    assert_eq!(known.map(Result::<Line, Unread>::from), Ok(Ok(Line::said())));
    assert_eq!(unknown.map(Result::<Line, Unread>::from), Ok(Err(Unread)));
}

#[test]
fn a_grammar_reads_the_text_it_knows_and_nothing_from_text_it_does_not() {
    assert_eq!(Numbered::read("7"), Some(Numbered(7)));
    assert_eq!(Numbered::read("seven"), None);
    assert_eq!(Numbered::parsed("seven"), Err(Unread));
}

#[test]
fn a_switch_is_on_when_the_json_said_true_and_off_when_it_said_false() {
    let read = |text: &str| Json::read::<Switch>(text).map_err(|unread| unread.to_string());
    assert_eq!(Switch::from(true), Switch::On);
    assert_eq!(Switch::from(false), Switch::Off);
    assert_eq!(read("true"), Ok(Switch::On));
    assert_eq!(read("false"), Ok(Switch::Off));
}
