use std::collections::BTreeMap;

use digest_ports::Digested;
use expand::{Derive, Embed};
use failure_derive::Embedded;
use file_ports::{Held, Location, Text};
use test_failure::{Embedded, Failed, Passed};

#[derive(Embedded)]
#[embedded("derived.toml", "derived.txt", "cached.json")]
struct Goldens;

#[derive(Debug, serde::Deserialize)]
struct Derived {
    ours: Vec<Text>,
    foreign: Vec<Text>,
    real: Vec<Text>,
    ask: Vec<Text>,
    protocol: Vec<Text>,
    edge: Vec<Text>,
    keyed: Vec<Text>,
    step: Vec<Text>,
    patch: Vec<Text>,
    next: Vec<Text>,
    request: Vec<Text>,
    constructors: Vec<Text>,
    generating: Vec<Text>,
    formatting: Vec<Text>,
    deserializing: Vec<Text>,
    checked_deserializing: Vec<Text>,
    serializing: Vec<Text>,
    parsed: Vec<Text>,
    spelled: Vec<Text>,
    columns: Vec<Text>,
    statement: Vec<Text>,
    embedded: Vec<Text>,
    cached: Vec<Text>,
}

#[test]
fn every_derive_expands_its_items_as_the_golden_says() -> Result<Passed, Failed> {
    let derived: Derived = Goldens::tree().cases(&Location::from("derived.toml"))?;
    let kinds = [
        (Derive::Ours, derived.ours),
        (Derive::Foreign, derived.foreign),
        (Derive::Real, derived.real),
        (Derive::Ask, derived.ask),
        (Derive::Protocol, derived.protocol),
        (Derive::Edge, derived.edge),
        (Derive::Keyed, derived.keyed),
        (Derive::Step, derived.step),
        (Derive::Patch, derived.patch),
        (Derive::Next, derived.next),
        (Derive::Request, derived.request),
        (Derive::Constructors, derived.constructors),
        (Derive::Generating, derived.generating),
        (Derive::Formatting, derived.formatting),
        (Derive::Deserializing, derived.deserializing),
        (Derive::CheckedDeserializing, derived.checked_deserializing),
        (Derive::Serializing, derived.serializing),
        (Derive::Parsed, derived.parsed),
        (Derive::Spelled, derived.spelled),
        (Derive::Columns, derived.columns),
    ];
    let pure = kinds.into_iter().flat_map(|(kind, items)| {
        items.into_iter().map(move |item| -> Result<String, Failed> {
            Ok(format!("{kind} {item}\n  {}\n", kind.derived(&item.as_ref().parse()?)))
        })
    });
    let (nowhere, empty) = (Location::default(), Held::default());
    let statements = derived.statement.iter().map(|item| -> Result<String, Failed> {
        let expanded = Embed::Statement.embedded(&item.as_ref().parse()?, &empty, &nowhere);
        Ok(format!("statement {item}\n  {expanded}\n"))
    });
    let trees = derived.embedded.iter().map(|item| -> Result<String, Failed> {
        let expanded = Embed::Tree.embedded(&item.as_ref().parse()?, &empty, &nowhere);
        Ok(format!("embedded {item}\n  {expanded}\n"))
    });
    let query = Location::from(format!(".sqlx/query-{}.json", Digested::of(&Text::from("SELECT said"))));
    let described = Goldens::tree().held().find(|held| held.path == Location::from("cached.json"));
    let entry = described.ok_or_else(|| Failed::from("the cached entry is embedded"))?;
    let cache = Held::from(BTreeMap::from([(query, entry.text)]));
    let cached = derived.cached.iter().map(|item| -> Result<String, Failed> {
        let expanded = Embed::Statement.embedded(&item.as_ref().parse()?, &cache, &nowhere);
        Ok(format!("cached {item}\n  {expanded}\n"))
    });
    let shown = pure.chain(statements).chain(trees).chain(cached).collect::<Result<String, Failed>>()?;
    Goldens::tree().golden(&Location::from("derived.txt")).checked(&shown)
}
