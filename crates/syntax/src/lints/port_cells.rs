use pipeline::Gathered;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::Lint;
use crate::model::{Name, Path, Use};
use crate::source::{Ported, Source};

#[derive(Debug)]
pub(crate) struct PortCells {
    found: Gathered<Found>,
    ported: Option<Ported>,
}

impl PortCells {
    const ROOTS: [&'static str; 3] = ["std", "core", "alloc"];
    const CELL: &'static str = "cell";

    fn celled(segments: &[Name<'_>]) -> Option<Found> {
        let following = segments.iter().skip(1);
        let celled = segments
            .iter()
            .zip(following)
            .find(|(root, module)| PortCells::ROOTS.iter().any(|known| *root == known) && **module == PortCells::CELL);
        celled.map(|(_root, module)| {
            Found::at(
                module.line(),
                "a cell from std::cell outside a port crate",
                "hold the value in the state that changes it, and move it with each step",
            )
        })
    }
}

impl Hooks for PortCells {
    fn import(&mut self, item: Use<'_>) -> Descent {
        let celled = item.leaves().into_iter().filter_map(|leaf| {
            let segments: Vec<Name<'_>> = leaf.path().iter().copied().chain(leaf.end().original).collect();
            PortCells::celled(&segments)
        });
        self.found.gathering(celled.collect());
        Descent::Over
    }

    fn path(&mut self, path: Path<'_>) -> Descent {
        let celled = PortCells::celled(&path.names().collect::<Vec<Name<'_>>>());
        self.found.gathering(Vec::from_iter(celled));
        Descent::Into
    }
}

impl<'file> Lint<'file> for PortCells {
    const HEADLINE: &'static str =
        "a cell's hidden mutation lives only in a port crate; elsewhere the state value is the cursor";

    type Fact = Findings;

    fn new(source: &'file Source) -> PortCells {
        PortCells { found: Gathered::default(), ported: source.ported() }
    }

    fn fact(self, source: &'file Source) -> Findings {
        let PortCells { found, ported } = self;
        Findings::found(PortCells::HEADLINE, source.shown(), ported.map_or(found, |_port| Gathered::default()))
    }
}
