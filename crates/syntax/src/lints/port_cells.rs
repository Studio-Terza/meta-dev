use proc_macro2::{Ident, Span};
use syn::{ItemUse, Path};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Lint, Reads};
use crate::source::{Ported, Source};
use crate::use_leaf::UseLeaf;

#[derive(Debug)]
pub(crate) struct PortCells {
    found: Vec<Found>,
    ported: Option<Ported>,
}

impl PortCells {
    const ROOTS: [&'static str; 3] = ["std", "core", "alloc"];
    const CELL: &'static str = "cell";

    fn celled<'ident>(segments: &[&'ident Ident]) -> Option<&'ident Ident> {
        let following = segments.iter().skip(1);
        segments
            .iter()
            .zip(following)
            .find(|(root, module)| PortCells::ROOTS.iter().any(|known| **root == known) && **module == PortCells::CELL)
            .map(|(_root, module)| *module)
    }

    fn flagged(span: Span) -> Found {
        Found::spanned(
            span,
            "a cell from std::cell outside a port crate",
            "hold the value in the state that changes it, and move it with each step",
        )
    }
}

#[derive::hooked]
impl Hooks for PortCells {
    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let leaves = UseLeaf::of_tree(&item.tree);
        let celled = leaves.iter().filter_map(|leaf| {
            let segments: Vec<&Ident> = leaf.path().iter().copied().chain(leaf.end().original).collect();
            PortCells::celled(&segments).map(|module| PortCells::flagged(module.span()))
        });
        self.found.extend(celled);
        Descent::Over
    }

    fn path(&mut self, path: &Path) -> Descent {
        let segments: Vec<&Ident> = path.segments.iter().map(|segment| &segment.ident).collect();
        self.found.extend(PortCells::celled(&segments).map(|module| PortCells::flagged(module.span())));
        Descent::Into
    }
}

impl<'file> Lint<'file> for PortCells {
    const HEADLINE: &'static str =
        "a cell's hidden mutation lives only in a port crate; elsewhere the state value is the cursor";
    const READS: Reads = Reads::All;

    type Fact = Findings;

    fn new(source: &'file Source) -> PortCells {
        PortCells { found: Vec::new(), ported: source.ported() }
    }

    fn fact(self, source: &'file Source) -> Findings {
        let PortCells { found, ported } = self;
        Findings::found(PortCells::HEADLINE, source.shown(), ported.map_or(found, |_port| Vec::new()))
    }
}
