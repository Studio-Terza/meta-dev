use std::collections::BTreeMap;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Lint, Reads};
use crate::model::{Alias, Macro, MethodCall, Module, Name, Path, Use, UseLeaf};
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct HiddenTypes {
    found: Vec<Found>,
    imported: BTreeMap<String, String>,
    bounded: Vec<Option<String>>,
}

impl HiddenTypes {
    const ERASING: [&'static str; 6] = ["Any", "TypeId", "type_id", "downcast", "downcast_ref", "downcast_mut"];
    const UNTYPED: [(&'static str, &'static str); 8] = [
        ("serde_json", "Value"),
        ("serde_json", "Map"),
        ("serde_json", "Number"),
        ("toml", "Value"),
        ("toml", "Table"),
        ("toml", "DeValue"),
        ("toml", "DeTable"),
        ("toml", "DeArray"),
    ];
    const BOUNDARY: &'static str = "boundary";

    fn erased(name: Name<'_>) -> Option<Found> {
        HiddenTypes::ERASING.iter().any(|erasing| name == erasing).then(|| {
            Found::at(
                name.line(),
                format_args!("{} erases a type", name.text()),
                "take a generic or name an enum of the known types",
            )
        })
    }

    fn untyped<'path>(&self, home: Option<&str>, names: impl IntoIterator<Item = Name<'path>>) -> Vec<Found> {
        let within = self.bounded.iter().flatten().next();
        let untyped = names.into_iter().filter(|name| {
            let resolved = home.or_else(|| self.imported.get(&name.text()).map(String::as_str));
            HiddenTypes::UNTYPED
                .iter()
                .any(|(crate_name, type_name)| resolved == Some(*crate_name) && name == type_name)
        });
        let found = untyped.map(|name| {
            Found::at(
                name.line(),
                format_args!("{} is untyped data outside a boundary module", name.text()),
                "parse it into typed structs inside a module named boundary",
            )
        });
        match within {
            Some(_boundary) => Vec::new(),
            None => found.collect(),
        }
    }
}

#[derive::hooked]
impl Hooks for HiddenTypes {
    fn path(&mut self, path: Path<'_>) -> Descent {
        let first = path.names().next();
        let home = first.map(Name::text);
        let erased = path.names().filter_map(HiddenTypes::erased);
        let untyped = self.untyped(None, first).into_iter().chain(self.untyped(home.as_deref(), path.names().skip(1)));
        let found: Vec<Found> = erased.chain(untyped).collect();
        self.found.extend(found);
        Descent::Into
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let leaves = item.leaves();
        let homed: Vec<(Option<String>, &UseLeaf<'_>)> =
            leaves.iter().map(|leaf| (leaf.path().first().map(|home| home.text()), leaf)).collect();
        let found: Vec<Found> =
            homed.iter().flat_map(|(home, leaf)| self.untyped(home.as_deref(), leaf.end().original)).collect();
        let imported = homed.into_iter().filter_map(|(home, leaf)| leaf.end().bound.map(Name::text).zip(home));
        self.imported.extend(imported);
        self.found.extend(found);
        Descent::Over
    }

    fn method_call(&mut self, call: MethodCall<'_>) -> Descent {
        self.found.extend(HiddenTypes::erased(call.method()));
        Descent::Into
    }

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.bounded.push(Some(module.name().text()).filter(|name| name == HiddenTypes::BOUNDARY));
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.bounded.pop();
    }

    fn alias(&mut self, alias: Alias<'_>) -> Descent {
        let name = alias.name();
        self.found.extend([Found::at(
            name.line(),
            format_args!("type {} renames a type", name.text()),
            "name the type itself, or make the alias a newtype",
        )]);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for HiddenTypes {
    const HEADLINE: &'static str = "no hidden types: a type stays in the compiler's view, never erased to Any, renamed by an alias or carried as untyped data";
    const READS: Reads = Reads::Every;

    type Fact = Findings;

    fn new(source: &'file Source) -> HiddenTypes {
        let bounded = source.module().names().iter().find(|name| *name == HiddenTypes::BOUNDARY).cloned();
        HiddenTypes { found: Vec::new(), imported: BTreeMap::new(), bounded: vec![bounded] }
    }

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(HiddenTypes::HEADLINE, source.shown(), self.found)
    }
}
