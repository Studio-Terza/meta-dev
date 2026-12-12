use json_derive::{Foreign, Ours};
use json_ports::{Foreign, Json, JsonFailure, Ours, Provenance};
use newtype_derive::{Newtype, Serialize};

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
struct Word(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(u32);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Shown(String);

#[derive(Ours, Debug, serde::Serialize)]
struct Line {
    word: Word,
    at: Count,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
struct Numbered(Count);

#[derive(Debug)]
struct Writing;

impl Writing {
    const WRITTEN: &'static str = r#"{"word":"a line","at":7}"#;

    fn written(line: &Line) -> Result<Shown, JsonFailure> {
        Json::Compact.written(line).map(Shown::new)
    }

    fn line() -> Line {
        Line { word: Word::new(String::from("a line")), at: Count::new(7) }
    }

    fn ours<Value: Provenance<Origin = Ours>>(value: Value) -> Value {
        value
    }

    fn foreign<Value: Provenance<Origin = Foreign>>(value: Value) -> Value {
        value
    }
}

#[test]
fn a_type_derived_ours_is_written_as_json_by_a_port_that_only_writes_what_we_wrote() {
    let written = Writing::written(&Writing::ours(Writing::line()));
    let said = Shown::new(String::from(Writing::WRITTEN));
    assert!(written.is_ok_and(|shown| shown == said));
}

#[test]
fn a_type_derived_foreign_is_marked_as_a_value_that_arrived_from_elsewhere() {
    let numbered = Numbered(Count::new(7));
    assert_eq!(Writing::foreign(numbered), numbered);
}
