use std::collections::BTreeMap;

use json_ports::{Fields, Foreign, Format, Json, Ours, Provenance, Schema, Shaped, Switch};

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Line {
    name: String,
    at: u32,
}

#[derive(serde::Deserialize, Debug, PartialEq, Eq)]
struct Loose {
    #[serde(default)]
    held: Switch,
}

impl Provenance for Loose {
    type Origin = Foreign;
}

impl Provenance for Line {
    type Origin = Ours;
}

impl Line {
    const WRITTEN: &'static str = r#"{"name":"a line","at":7}"#;

    fn said() -> Line {
        Line { name: String::from("a line"), at: 7 }
    }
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
fn a_stream_of_json_values_is_read_one_value_at_a_time() {
    let stream = format!("{}\n{}\n", Line::WRITTEN, r#"{"name":"another","at":8}"#);
    let every = |text: &str| {
        Json::every::<Line>(text)
            .map(|read| read.map_err(|unread| unread.to_string()))
            .collect::<Result<Vec<Line>, String>>()
    };
    let another = Line { name: String::from("another"), at: 8 };
    assert_eq!(every(&stream), Ok(vec![Line::said(), another]));
    let first = |text: &str| Json::first::<Line>(text).map(|read| read.map_err(|unread| unread.to_string()));
    let unread = every("[]").map(|_read| Line::said());
    assert_eq!(first(&stream), Some(Ok(Line::said())));
    assert_eq!(every(""), Ok(Vec::new()));
    assert_eq!(first(""), None);
    assert_eq!(first("[]"), Some(unread));
}

#[test]
fn fields_are_written_back_as_they_were_read_without_the_one_left_out() {
    let read = Json::read::<Fields>(r#"{"line":{"name":"a line","at":7},"spare":2}"#);
    let written = read.and_then(|fields| Json::Compact.written(&fields.without("spare")));
    let kept = String::from(r#"{"line":{"name":"a line","at":7}}"#);
    assert_eq!(written.map(|text| text.to_string()).map_err(|unwritten| unwritten.to_string()), Ok(kept));
}

#[test]
fn a_switch_is_on_when_the_json_said_true_and_off_when_it_said_false() {
    let read = |text: &str| Json::read::<Loose>(text).map(|loose| loose.held).map_err(|unread| unread.to_string());
    assert_eq!(Switch::from(true), Switch::On);
    assert_eq!(Switch::from(false), Switch::Off);
    assert_eq!(read(r#"{"held":true}"#), Ok(Switch::On));
    assert_eq!(["{\"held\":false}", "{}"].map(read), [Ok(Switch::Off), Ok(Switch::Off)]);
}
