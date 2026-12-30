use std::process::ExitCode;

use expand::Expansion;
use expand::asking::Asking;
use expand::edge::Edge;
use expand::machine::Keyed;
use expand::newtype::{Constructors, Deserializing, Formatting, Generating, Parsed, Serializing, Storing};
use expand::patch::Patch;
use expand::port::{Ask, Protocol, Real, Request, Resource};
use expand::provenance::{Foreign, Ours};
use expand::shaped::Shaped;
use expand::state::Next;
use expand::store::{ColumnName, Columns, Entry, Spelled, Statement};
use expand::tree::Embedded;
use file_ports::{Absent, Location};
use proc_macro2::TokenStream;
use test_failure::{Failed, Passed};

const COLUMNS: &str = r#"{"describe": {"columns": [{"name": "a", "type_info": "Text"}, {"name": "b", "type_info": "Integer"}, {"name": "c", "type_info": "Null"}], "parameters": {"Right": 0}, "nullable": [true, false]}}"#;
const TWO_PARAMETERS: &str = r#"{"describe": {"columns": [], "parameters": {"Right": 2}, "nullable": []}}"#;
const ONE_PARAMETER: &str = r#"{"describe": {"columns": [{"name": "said", "type_info": "Text"}], "parameters": {"Right": 1}, "nullable": [false]}}"#;

impl json_ports::Provenance for Derived {
    type Origin = json_ports::Foreign;
}

#[derive(Debug, serde::Deserialize)]
struct Derived {
    ours: Vec<String>,
    foreign: Vec<String>,
    shaped: Vec<String>,
    real: Vec<String>,
    resource: Vec<String>,
    ask: Vec<String>,
    protocol: Vec<String>,
    edge: Vec<String>,
    keyed: Vec<String>,
    asking: Vec<String>,
    patch: Vec<String>,
    next: Vec<String>,
    request: Vec<String>,
    constructors: Vec<String>,
    generating: Vec<String>,
    formatting: Vec<String>,
    deserializing: Vec<String>,
    serializing: Vec<String>,
    storing: Vec<String>,
    parsed: Vec<String>,
    spelled: Vec<String>,
    columns: Vec<String>,
    statement: Vec<String>,
    embedded: Vec<String>,
    cached: Vec<String>,
}

#[test]
fn a_cached_query_binds_only_what_it_takes_and_describes_its_columns() -> Result<ExitCode, Failed> {
    let entry = || serde_json::from_str::<Entry<String>>(TWO_PARAMETERS);
    let told = |given: &[u8]| {
        let taken = entry().map(|found| found.bound(given));
        taken.map(|bound| match bound {
            Ok(_entry) => String::from("bound"),
            Err(refusal) => refusal.to_string(),
        })
    };
    let unbound = |given: usize| format!("the query takes 2 parameters but {given} are bound");
    assert_eq!([told(&[1])?, told(&[1, 2])?, told(&[1, 2, 3])?], [unbound(1), String::from("bound"), unbound(3)]);
    let described: Entry<String> = serde_json::from_str(COLUMNS)?;
    let columns: Vec<String> = described
        .columns()
        .iter()
        .map(|column| {
            let possible = column.possible().map(AsRef::as_ref);
            let ty = column.ty().map(|ty| quote::quote!(#ty).to_string());
            format!("{} {ty:?} {possible:?}", column.as_ref())
        })
        .collect();
    Passed::equal(
        columns.iter().map(String::as_str).collect::<Vec<&str>>().as_slice(),
        &[
            "a Some(\":: store_ports :: Textual\") Some(\"a\")",
            "b Some(\":: store_ports :: Integral\") None",
            "c None Some(\"c\")",
        ],
    )
}

#[test]
fn every_derive_expands_its_items_as_the_golden_says() -> Result<ExitCode, Failed> {
    let derived: Derived = test_failure::cases!("tests/derived.toml")?;
    let expanded = |kind: &str, item: &String, made: fn(TokenStream) -> TokenStream| -> Result<String, Failed> {
        Ok(format!("{kind} {item}\n  {}\n", made(item.parse::<TokenStream>()?)))
    };
    let shown = derived
        .ours
        .iter()
        .map(|item| expanded("ours", item, Ours::derived))
        .chain(derived.foreign.iter().map(|item| expanded("foreign", item, Foreign::derived)))
        .chain(derived.shaped.iter().map(|item| expanded("shaped", item, Shaped::derived)))
        .chain(derived.real.iter().map(|item| expanded("real", item, Real::derived)))
        .chain(derived.ask.iter().map(|item| expanded("ask", item, Ask::derived)))
        .chain(derived.protocol.iter().map(|item| expanded("protocol", item, Protocol::derived)))
        .chain(derived.edge.iter().map(|item| expanded("edge", item, Edge::derived)))
        .chain(derived.keyed.iter().map(|item| expanded("keyed", item, Keyed::derived)))
        .chain(derived.asking.iter().map(|item| expanded("asking", item, Asking::derived)))
        .chain(derived.patch.iter().map(|item| expanded("patch", item, Patch::derived)))
        .chain(derived.next.iter().map(|item| expanded("next", item, Next::derived)))
        .chain(derived.request.iter().map(|item| expanded("request", item, Request::derived)))
        .chain(derived.resource.iter().map(|item| expanded("resource", item, Resource::derived)))
        .chain(derived.constructors.iter().map(|item| expanded("constructors", item, Constructors::derived)))
        .chain(derived.generating.iter().map(|item| expanded("generating", item, Generating::derived)))
        .chain(derived.formatting.iter().map(|item| expanded("formatting", item, Formatting::derived)))
        .chain(derived.deserializing.iter().map(|item| expanded("deserializing", item, Deserializing::derived)))
        .chain(derived.serializing.iter().map(|item| expanded("serializing", item, Serializing::derived)))
        .chain(derived.storing.iter().map(|item| expanded("storing", item, Storing::derived)))
        .chain(derived.parsed.iter().map(|item| expanded("parsed", item, Parsed::derived)))
        .chain(derived.spelled.iter().map(|item| expanded("spelled", item, Spelled::derived)))
        .chain(derived.columns.iter().map(|item| expanded("columns", item, Columns::derived)))
        .chain(
            derived.statement.iter().map(|item| expanded("statement", item, |tokens| Statement::read(tokens, &Absent))),
        )
        .chain(
            derived
                .embedded
                .iter()
                .map(|item| expanded("embedded", item, |tokens| Embedded::read(tokens, &Absent, &Location::from(".")))),
        )
        .chain(derived.cached.iter().map(|item| {
            let held = |tokens: TokenStream| -> Result<TokenStream, Failed> {
                let entry: Entry<ColumnName> = serde_json::from_str(ONE_PARAMETER)?;
                let read = syn::parse2::<Statement>(tokens).and_then(|statement| statement.expanded(Ok(entry)));
                Ok(match read {
                    Ok(expansion) => expansion,
                    Err(error) => error.to_compile_error(),
                })
            };
            Ok(format!("cached {item}\n  {}\n", held(item.parse::<TokenStream>()?)?))
        }))
        .collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/derived.txt").checked(&shown)
}
