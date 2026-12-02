use std::process::ExitCode;

use expand::edge::Edge;
use expand::hooked::Hooked;
use expand::machine::Keyed;
use expand::patch::Patch;
use expand::port::{Protocol, Real, Request};
use expand::provenance::{Foreign, Ours};
use expand::state::Next;
use expand::step::Step;
use expand::store::Entry;
use expand::{Expansion, Input};
use proc_macro2::TokenStream;
use test_failure::{Failed, Passed};

const COLUMNS: &str = r#"{"describe": {"columns": [{"name": "a", "type_info": "Text"}, {"name": "b", "type_info": "Integer"}, {"name": "c", "type_info": "Null"}], "parameters": {"Right": 0}, "nullable": [true, false]}}"#;
const TWO_PARAMETERS: &str = r#"{"describe": {"columns": [], "parameters": {"Right": 2}, "nullable": []}}"#;

#[derive(Debug, serde::Deserialize)]
struct Derived {
    ours: Vec<String>,
    foreign: Vec<String>,
    real: Vec<String>,
    protocol: Vec<String>,
    edge: Vec<String>,
    keyed: Vec<String>,
    step: Vec<String>,
    patch: Vec<String>,
    next: Vec<String>,
    request: Vec<String>,
    hooked: Vec<String>,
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
            format!("{} {:?} {:?}", column.as_ref(), column.storage().spelled(), column.nullable().possible())
        })
        .collect();
    Passed::equal(
        columns.iter().map(String::as_str).collect::<Vec<&str>>().as_slice(),
        &["a Some(\"::std::string::String\") Some(Possible)", "b Some(\"i64\") None", "c None Some(Possible)"],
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
        .map(|item| expanded("ours", item, Input::<Ours>::derived))
        .chain(derived.foreign.iter().map(|item| expanded("foreign", item, Input::<Foreign>::derived)))
        .chain(derived.real.iter().map(|item| expanded("real", item, Input::<Real>::derived)))
        .chain(derived.protocol.iter().map(|item| expanded("protocol", item, Input::<Protocol>::derived)))
        .chain(derived.edge.iter().map(|item| expanded("edge", item, Input::<Edge>::derived)))
        .chain(derived.keyed.iter().map(|item| expanded("keyed", item, Input::<Keyed>::derived)))
        .chain(derived.step.iter().map(|item| expanded("step", item, |made| Step::expanded(TokenStream::new(), made))))
        .chain(derived.patch.iter().map(|item| expanded("patch", item, Input::<Patch>::derived)))
        .chain(derived.next.iter().map(|item| expanded("next", item, Input::<Next>::derived)))
        .chain(derived.request.iter().map(|item| expanded("request", item, Input::<Request>::derived)))
        .chain(derived.hooked.iter().map(|item| expanded("hooked", item, Hooked::derived)))
        .collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/derived.txt").checked(&shown)
}
