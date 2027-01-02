use json_derive::{Foreign, Ours, Shaped};
use json_ports::{Foreign, Json, Ours, Provenance, Shaped};
use newtype_derive::{Newtype, Serialize};

#[derive(Newtype, Serialize, Shaped, Debug)]
struct Word(String);

#[derive(Newtype, Serialize, Shaped, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(u32);

#[derive(Ours, Shaped, Debug, serde::Serialize)]
struct Line {
    word: Word,
    at: Count,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
struct Numbered(Count);

#[derive(Ours, Clone, Copy, Debug, PartialEq, Eq)]
struct Held<Inner>(Inner);

#[derive(Shaped, strum::Display, Debug)]
enum Level {
    Ideal,
    High,
}

trait Marked<Origin>: Sized {
    fn unmarked(self) -> Self {
        self
    }
}

impl<Value> Marked<Foreign> for Value {}

impl<Value: Provenance<Origin = Ours>> Marked<Ours> for Value {}

impl Numbered {
    fn foreign<Value: Provenance<Origin = Foreign>>(value: Value) -> Value {
        value
    }
}

#[test]
fn a_type_derived_ours_is_written_as_json_by_a_port_that_only_writes_what_we_wrote() {
    let written = Json::Compact.written(&Line { word: Word(String::from("a line")), at: Count(7) });
    let shown = written.map(|text| text.to_string()).map_err(|unwritten| unwritten.to_string());
    assert_eq!(shown, Ok(r#"{"word":"a line","at":7}"#.to_owned()));
}

#[test]
fn a_type_derived_foreign_arrived_from_elsewhere_and_so_did_what_holds_it() {
    let numbered = Numbered(Count(7));
    assert_eq!(Numbered::foreign(numbered), numbered);
    assert_eq!(Held(numbered).unmarked(), Held(numbered));
}

#[test]
fn a_type_derived_shaped_has_the_schema_of_its_named_fields_or_of_its_variants() {
    let fields = r#"{"at":{"type":"integer"},"word":{"type":"string"}}"#;
    let expected = format!(r#"{{"type":"object","properties":{fields},"required":["at","word"]}}"#);
    assert_eq!(Line::schema().to_string(), expected);
    let shown = Level::schema().to_string();
    assert!([Level::Ideal, Level::High].iter().all(|level| shown.contains(&format!(r#""{level}""#))));
}
