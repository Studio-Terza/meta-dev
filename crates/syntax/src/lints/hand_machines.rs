use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::Lint;
use crate::model::{Impl, Name, Path, Use, UseEnd};
use crate::source::Source;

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

    fn found(ident: Name<'_>) -> Found {
        Found::at(
            ident.line(),
            format_args!("hand-written impl {}", ident.text()),
            "derive it: Edge and State name their plain step function, Keyed writes each map, Next drives a \
             branch, and Request spells a command",
        )
    }

    fn bound(end: UseEnd<'_>) -> Vec<String> {
        end.bound
            .map_or_else(|| HandMachines::TRAITS.into_iter().map(str::to_owned).collect(), |bound| vec![bound.text()])
    }

    fn homed(path: Path<'_>) -> Option<Name<'_>> {
        let root = path.names().next().filter(|root| *root == HandMachines::HOME)?;
        path.names().next_back().filter(|last| *last != root)
    }
}

impl Hooks for HandMachines {
    fn import(&mut self, item: Use<'_>) -> Descent {
        let leaves = item.leaves();
        let from_home =
            leaves.iter().filter(|leaf| leaf.path().first().is_some_and(|root| *root == HandMachines::HOME));
        self.imported.joining(from_home.flat_map(|leaf| HandMachines::bound(leaf.end())).collect());
        Descent::Over
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let foreign = self.package != HandMachines::HOME;
        let implemented = item.implemented().filter(|_| foreign);
        let homed = implemented.and_then(HandMachines::homed).map(HandMachines::found);
        self.qualified.joining(Vec::from_iter(homed));
        let single = implemented.filter(|named| named.names().len() == 1).and_then(|named| named.names().next_back());
        let bare = single.map(|name| Implemented { spelled: name.text(), found: HandMachines::found(name) });
        self.bare.joining(Vec::from_iter(bare));
        Descent::Into
    }
}

impl<'file> Lint<'file> for HandMachines {
    const HEADLINE: &'static str =
        "a machine's edges, states and maps are derived; only the machine crate implements its traits by hand";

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
        let found: Vec<Found> = qualified.into_iter().chain(imports.map(|implemented| implemented.found)).collect();
        Findings::found(HandMachines::HEADLINE, source.shown(), found)
    }
}
