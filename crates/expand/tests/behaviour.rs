use std::io;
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
use expand::store::{CacheFile, Columns, Entry, Statement};
use expand::tree::Embedded;
use expand::{Expansion, Input};
use file_ports::{Absent, FileFailure, Location, Text};
use proc_macro2::TokenStream;
use test_failure::{Failed, Passed};

const COLUMNS: &str = r#"{"describe": {"columns": [{"name": "a", "type_info": "Text"}, {"name": "b", "type_info": "Integer"}, {"name": "c", "type_info": "Null"}], "parameters": {"Right": 0}, "nullable": [true, false]}}"#;
const TWO_PARAMETERS: &str = r#"{"describe": {"columns": [], "parameters": {"Right": 2}, "nullable": []}}"#;
const ONE_PARAMETER: &str = r#"{"describe": {"columns": [{"name": "name", "type_info": "Text"}, {"name": "tally", "type_info": "Integer"}], "parameters": {"Right": 1}, "nullable": [false, true]}}"#;

#[derive(Debug, serde::Deserialize)]
struct Derived {
    ours: Vec<String>,
    foreign: Vec<String>,
    real: Vec<String>,
    resource: Vec<String>,
    ask: Vec<String>,
    protocol: Vec<String>,
    edge: Vec<String>,
    keyed: Vec<String>,
    step: Vec<String>,
    patch: Vec<String>,
    next: Vec<String>,
    request: Vec<String>,
    newtype: Vec<String>,
    arbitrary: Vec<String>,
    display: Vec<String>,
    deserialize: Vec<String>,
    checked_deserialize: Vec<String>,
    serialize: Vec<String>,
    parsed: Vec<String>,
    spelled: Vec<String>,
    columns: Vec<String>,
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
fn a_query_is_cached_under_the_digest_of_the_sql_it_holds() -> Result<ExitCode, Failed> {
    let located = |sql: &str| CacheFile::from(sql).located(".sqlx").display().to_string();
    Passed::all([
        Passed::equal(&located("SELECT 1"), &located("SELECT 1")),
        Passed::equal(&(located("SELECT 1") == located("SELECT 2")), &false),
        Passed::equal(&located("SELECT 1").contains(".sqlx/"), &true),
        Passed::equal(&(located("SELECT 1").len() > ".sqlx/".len()), &true),
    ])
}

#[test]
fn a_statement_whose_query_is_cached_binds_its_fields_and_decodes_its_columns() -> Result<ExitCode, Failed> {
    let cached = |text: &'static str| move |_path: &Location| Ok(Text::new(String::from(text)));
    let written = Statement::read(
        "#[statement(\"INSERT INTO held (name) VALUES (?1)\")] struct Only { name: Name }".parse::<TokenStream>()?,
        cached(ONE_PARAMETER),
    );
    let rowed = Statement::read(
        "#[statement(\"SELECT name, tally FROM held WHERE name = ?1\", Row = Held)] struct Only { name: Name }"
            .parse::<TokenStream>()?,
        cached(ONE_PARAMETER),
    );
    let unbound = Statement::read(
        "#[statement(\"SELECT name, tally FROM held\")] struct Only;".parse::<TokenStream>()?,
        cached(ONE_PARAMETER),
    );
    let unmapped = Statement::read(
        "#[statement(\"SELECT a, b, c FROM held\", Row = Held)] struct Only;".parse::<TokenStream>()?,
        cached(COLUMNS),
    );
    let unparsed = Statement::read(
        "#[statement(\"SELECT 1\")] struct Only;".parse::<TokenStream>()?,
        cached("not the json a cached query holds"),
    );
    let said = |shown: &TokenStream| shown.to_string();
    Passed::all([
        Passed::equal(&said(&written).contains("Prepared :: written"), &true),
        Passed::equal(&said(&written).contains("IntoArgument :: into_argument"), &true),
        Passed::equal(&said(&rowed).contains("Prepared :: read"), &true),
        Passed::equal(&said(&rowed).contains("name : :: core :: convert :: Into :: into"), &true),
        Passed::equal(&said(&rowed).contains(":: std :: string :: String as :: store_ports :: FromValue"), &true),
        Passed::equal(&said(&rowed).contains("i64 > as :: store_ports :: FromValue"), &true),
        Passed::equal(&said(&unbound).contains("the query takes 1 parameters but 0 are bound"), &true),
        Passed::equal(&said(&unmapped).contains("maps to no Rust type"), &true),
        Passed::equal(&said(&unparsed).contains("cannot parse the cached query"), &true),
    ])
}

#[test]
fn a_statement_or_an_embedded_tree_that_reads_nothing_expands_to_the_error_it_names() -> Result<ExitCode, Failed> {
    let uncached = |_path: &Location| Err(FileFailure::Missing(io::Error::from(io::ErrorKind::NotFound)));
    let statement = Statement::read("#[statement(\"SELECT 1\")] struct Only;".parse::<TokenStream>()?, uncached);
    let unmarked = Statement::read("struct Only;".parse::<TokenStream>()?, uncached);
    let rowed =
        Statement::read("#[statement(\"SELECT 1\", Row = Held)] struct Only;".parse::<TokenStream>()?, uncached);
    let miskeyed =
        Statement::read("#[statement(\"SELECT 1\", Held = Held)] struct Only;".parse::<TokenStream>()?, uncached);
    let embedded =
        Embedded::read("#[embedded(\"fixtures\")] struct Held;".parse::<TokenStream>()?, &Absent, &Location::from("."));
    let unnamed = Embedded::read("struct Held;".parse::<TokenStream>()?, &Absent, &Location::from("."));
    let said = |shown: &TokenStream| shown.to_string();
    Passed::all([
        Passed::equal(&said(&statement).contains("compile_error"), &true),
        Passed::equal(&said(&statement).contains("regenerate the query cache"), &true),
        Passed::equal(&said(&unmarked).contains("a statement names its SQL"), &true),
        Passed::equal(&said(&rowed).contains("regenerate the query cache"), &true),
        Passed::equal(&said(&miskeyed).contains("a statement names its SQL"), &true),
        Passed::equal(&said(&embedded).contains("compile_error"), &true),
        Passed::equal(&said(&unnamed).contains("an embedded tree names its folder"), &true),
    ])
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
        .chain(derived.ask.iter().map(|item| expanded("ask", item, Input::<Ask>::derived)))
        .chain(derived.protocol.iter().map(|item| expanded("protocol", item, Input::<Protocol>::derived)))
        .chain(derived.edge.iter().map(|item| expanded("edge", item, Input::<Edge>::derived)))
        .chain(derived.keyed.iter().map(|item| expanded("keyed", item, Input::<Keyed>::derived)))
        .chain(derived.step.iter().map(|item| expanded("step", item, Input::<Step>::derived)))
        .chain(derived.patch.iter().map(|item| expanded("patch", item, Input::<Patch>::derived)))
        .chain(derived.next.iter().map(|item| expanded("next", item, Input::<Next>::derived)))
        .chain(derived.request.iter().map(|item| expanded("request", item, Input::<Request>::derived)))
        .chain(derived.resource.iter().map(|item| expanded("resource", item, Input::<Resource>::derived)))
        .chain(derived.newtype.iter().map(|item| expanded("newtype", item, Input::<Constructors>::derived)))
        .chain(derived.arbitrary.iter().map(|item| expanded("arbitrary", item, Input::<Generating>::derived)))
        .chain(derived.display.iter().map(|item| expanded("display", item, Input::<Formatting>::derived)))
        .chain(derived.deserialize.iter().map(|item| expanded("deserialize", item, Input::<Deserializing>::derived)))
        .chain(
            derived
                .checked_deserialize
                .iter()
                .map(|item| expanded("checked_deserialize", item, Input::<CheckedDeserializing>::derived)),
        )
        .chain(derived.serialize.iter().map(|item| expanded("serialize", item, Input::<Serializing>::derived)))
        .chain(derived.parsed.iter().map(|item| expanded("parsed", item, Input::<Parsed>::derived)))
        .chain(derived.spelled.iter().map(|item| expanded("spelled", item, Input::<Spelled>::derived)))
        .chain(derived.columns.iter().map(|item| expanded("columns", item, Columns::derived)))
        .collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/derived.txt").checked(&shown)
}
