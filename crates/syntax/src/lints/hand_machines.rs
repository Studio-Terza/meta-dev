use proc_macro2::Ident;
use syn::{ItemImpl, ItemUse, Path};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Lint, Reads};
use crate::source::Source;
use crate::use_leaf::{UseEnd, UseLeaf};

#[derive(Debug)]
struct Implemented {
    spelled: String,
    found: Found,
}

#[derive(Debug)]
pub(crate) struct HandMachines {
    qualified: Vec<Found>,
    bare: Vec<Implemented>,
    imported: Vec<String>,
    package: String,
}

impl HandMachines {
    const TRAITS: [&'static str; 5] = ["Edge", "Keyed", "State", "Driven", "Request"];
    const HOME: &'static str = "machine";

    fn found(ident: &Ident) -> Found {
        Found::spanned(
            ident.span(),
            format_args!("hand-written impl {ident}"),
            "derive it: Edge and State name their plain step function, Keyed writes each map, Next drives a \
             branch, and Request spells a command",
        )
    }

    fn bound(end: UseEnd<'_>) -> Vec<String> {
        end.bound.map_or_else(
            || HandMachines::TRAITS.into_iter().map(str::to_owned).collect(),
            |bound| vec![bound.to_string()],
        )
    }

    fn homed(path: &Path) -> Option<&Ident> {
        let root = path.segments.first().filter(|root| root.ident == HandMachines::HOME)?;
        path.segments.last().map(|last| &last.ident).filter(|last| **last != root.ident)
    }
}

#[derive::hooked]
impl Hooks for HandMachines {
    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let leaves = UseLeaf::of_tree(&item.tree);
        let from_home =
            leaves.iter().filter(|leaf| leaf.path().first().is_some_and(|root| *root == HandMachines::HOME));
        self.imported.extend(from_home.flat_map(|leaf| HandMachines::bound(leaf.end())));
        Descent::Over
    }

    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let foreign = self.package != HandMachines::HOME;
        let implemented = item.trait_.as_ref().map(|(_, named, _)| named).filter(|_| foreign);
        self.qualified.extend(implemented.and_then(HandMachines::homed).map(HandMachines::found));
        let single = implemented.filter(|named| named.segments.len() == 1).and_then(|named| named.segments.last());
        self.bare.extend(single.map(|segment| Implemented {
            spelled: segment.ident.to_string(),
            found: HandMachines::found(&segment.ident),
        }));
        Descent::Into
    }
}

impl<'file> Lint<'file> for HandMachines {
    const HEADLINE: &'static str =
        "a machine's edges, states and maps are derived; only the machine crate implements its traits by hand";
    const READS: Reads = Reads::Every;

    type Fact = Findings;

    fn new(source: &'file Source) -> HandMachines {
        HandMachines {
            qualified: Vec::new(),
            bare: Vec::new(),
            imported: Vec::new(),
            package: source.package().name().to_owned(),
        }
    }

    fn fact(self, source: &'file Source) -> Findings {
        let HandMachines { qualified, bare, imported, .. } = self;
        let imports = bare.into_iter().filter(|implemented| imported.contains(&implemented.spelled));
        let found = qualified.into_iter().chain(imports.map(|implemented| implemented.found)).collect();
        Findings::found(HandMachines::HEADLINE, source.shown(), found)
    }
}
