use std::process::ExitCode;

use expand::edge::Edge;
use expand::machine::Keyed;
use expand::newtype::{
    CheckedDeserializing, Constructors, Deserializing, Formatting, Generating, Parsed, Serializing, Spelled,
};
use expand::patch::Patch;
use expand::port::{Ask, Protocol, Real, Request, Resource};
use expand::provenance::{Foreign, Ours};
use expand::state::Next;
use expand::step::Step;
use expand::store::{Columns, Entry, Nullable, Schema, Statement};
use expand::{Expansion, Input};
use failure_derive::Embedded;
use file_ports::{Absent, Location};
use proc_macro2::TokenStream;
use test_failure::{Embedded, Failed, Passed};

#[derive(Embedded)]
#[embedded("derived.toml", "derived.txt")]
struct Goldens;

#[derive(Debug)]
struct Unread;

impl Unread {
    fn statement(tokens: TokenStream) -> TokenStream {
        Statement::read(tokens, &Absent)
    }

    fn schema(tokens: TokenStream) -> TokenStream {
        Schema::read(tokens, &Absent, &Location::default())
    }
}

const COLUMNS: &str = r#"{"describe": {"columns": [{"name": "a", "type_info": "Text"}, {"name": "b", "type_info": "Integer"}, {"name": "c", "type_info": "Null"}], "parameters": {"Right": 0}, "nullable": [true, false]}}"#;
const TWO_PARAMETERS: &str = r#"{"describe": {"columns": [], "parameters": {"Right": 2}, "nullable": []}}"#;

#[derive(Debug, serde::Deserialize)]
struct Derived {
    ours: Vec<String>,
    foreign: Vec<String>,
    real: Vec<String>,
    ask: Vec<String>,
    protocol: Vec<String>,
    edge: Vec<String>,
    keyed: Vec<String>,
    step: Vec<String>,
    patch: Vec<String>,
    next: Vec<String>,
    request: Vec<String>,
    newtype: Vec<String>,
    spelled: Vec<String>,
    parsed: Vec<String>,
    generating: Vec<String>,
    formatting: Vec<String>,
    serializing: Vec<String>,
    deserializing: Vec<String>,
    checked_deserializing: Vec<String>,
    columns: Vec<String>,
    resource: Vec<String>,
    statement: Vec<String>,
    schema: Vec<String>,
}

#[test]
fn a_cached_query_binds_only_what_it_takes_and_describes_its_columns() -> Result<ExitCode, Failed> {
    let entry: Entry<String> = serde_json::from_str(TWO_PARAMETERS)?;
    let refused = [1, 2, 3].map(|given| entry.bound(given).map_err(|refusal| refusal.to_string()));
    let unbound = |given: usize| Err(format!("the query takes 2 parameters but {given} are bound"));
    assert_eq!(refused, [unbound(1), Ok(2), unbound(3)]);
    let described: Entry<String> = serde_json::from_str(COLUMNS)?;
    let columns: Vec<String> = described
        .columns()
        .iter()
        .map(|column| {
            let possible = column.made(Nullable::possible);
            format!("{} {:?} {possible:?}", column.as_ref(), column.storage().spelled())
        })
        .collect();
    Passed::equal(
        columns.iter().map(String::as_str).collect::<Vec<&str>>().as_slice(),
        &["a Some(\"::std::string::String\") Some(Possible)", "b Some(\"i64\") None", "c None Some(Possible)"],
    )
}

#[test]
fn every_derive_expands_its_items_as_the_golden_says() -> Result<ExitCode, Failed> {
    let derived: Derived = Goldens::tree().cases(&Location::from("derived.toml"))?;
    let expanded = |kind: &str, item: &String, made: fn(TokenStream) -> TokenStream| -> Result<String, Failed> {
        Ok(format!("{kind} {item}\n  {}\n", made(item.parse::<TokenStream>()?)))
    };
    let shown = derived
        .ours
        .iter()
        .map(|item| expanded("ours", item, Input::<Ours>::derived))
        .chain(derived.foreign.iter().map(|item| expanded("foreign", item, Input::<Foreign>::derived)))
        .chain(derived.real.iter().map(|item| expanded("real", item, Input::<Real>::derived)))
        .chain(derived.ask.iter().map(|item| expanded("ask", item, Input::<Ask>::derived)))
        .chain(derived.protocol.iter().map(|item| expanded("protocol", item, Input::<Protocol>::derived)))
        .chain(derived.edge.iter().map(|item| expanded("edge", item, Input::<Edge>::derived)))
        .chain(derived.keyed.iter().map(|item| expanded("keyed", item, Input::<Keyed>::derived)))
        .chain(derived.step.iter().map(|item| expanded("step", item, Input::<Step>::derived)))
        .chain(derived.patch.iter().map(|item| expanded("patch", item, Input::<Patch>::derived)))
        .chain(derived.next.iter().map(|item| expanded("next", item, Input::<Next>::derived)))
        .chain(derived.request.iter().map(|item| expanded("request", item, Input::<Request>::derived)))
        .chain(derived.newtype.iter().map(|item| expanded("newtype", item, Input::<Constructors>::derived)))
        .chain(derived.spelled.iter().map(|item| expanded("spelled", item, Input::<Spelled>::derived)))
        .chain(derived.parsed.iter().map(|item| expanded("parsed", item, Input::<Parsed>::derived)))
        .chain(derived.generating.iter().map(|item| expanded("generating", item, Input::<Generating>::derived)))
        .chain(derived.formatting.iter().map(|item| expanded("formatting", item, Input::<Formatting>::derived)))
        .chain(derived.serializing.iter().map(|item| expanded("serializing", item, Input::<Serializing>::derived)))
        .chain(
            derived.deserializing.iter().map(|item| expanded("deserializing", item, Input::<Deserializing>::derived)),
        )
        .chain(
            derived
                .checked_deserializing
                .iter()
                .map(|item| expanded("checked deserializing", item, Input::<CheckedDeserializing>::derived)),
        )
        .chain(derived.columns.iter().map(|item| expanded("columns", item, Columns::derived)))
        .chain(derived.resource.iter().map(|item| expanded("resource", item, Input::<Resource>::derived)))
        .chain(derived.statement.iter().map(|item| expanded("statement", item, Unread::statement)))
        .chain(derived.schema.iter().map(|item| expanded("schema", item, Unread::schema)))
        .collect::<Result<String, Failed>>()?;
    Goldens::tree().golden(&Location::from("derived.txt")).checked(&shown)
}
