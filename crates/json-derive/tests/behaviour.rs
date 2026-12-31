use json_derive::{Ours, Shaped};
use json_ports::{Json, JsonFailure, Shaped};
use newtype::Newtype;
use newtype_derive::{Newtype, Serialize};

#[derive(Newtype, Serialize, Shaped, Clone, Debug, PartialEq, Eq)]
struct Word(String);

#[derive(Newtype, Serialize, Shaped, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(u32);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Shown(String);

#[derive(Ours, Shaped, Debug, serde::Serialize)]
struct Line {
    word: Word,
    at: Count,
}

#[derive(Debug)]
struct Writing;

impl Writing {
    const WRITTEN: &'static str = r#"{"word":"a line","at":7}"#;

    fn written(line: &Line) -> Result<Shown, JsonFailure> {
        Json::Compact.written(line).map(|text| Shown(text.to_string()))
    }

    fn line() -> Line {
        Line { word: Word::new(String::from("a line")), at: Count::new(7) }
    }
}

#[test]
fn a_type_derived_ours_is_written_as_json_by_a_port_that_only_writes_what_we_wrote() {
    let written = Writing::written(&Writing::line());
    let said = Shown::new(String::from(Writing::WRITTEN));
    assert!(written.is_ok_and(|shown| shown == said));
}

#[test]
fn a_type_derived_shaped_has_the_schema_of_its_named_fields() {
    let fields = r#"{"at":{"type":"integer"},"word":{"type":"string"}}"#;
    let expected = format!(r#"{{"type":"object","properties":{fields},"required":["at","word"]}}"#);
    assert_eq!(Line::schema().to_string(), expected);
}
