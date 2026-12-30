use std::collections::BTreeSet;
use std::fmt;

use petgraph::algo::tarjan_scc;
use petgraph::graphmap::DiGraphMap;

use crate::{Graph, Named, Spelled};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Circled<'doc>(BTreeSet<Named<'doc>>);

impl<'doc> Graph<'doc> {
    #[must_use]
    pub fn circled(&self) -> BTreeSet<Circled<'doc>> {
        let within = self.arrows.all_edges().filter(|(from, output, _)| {
            let home = from.home();
            self.features.contains(&home) && home == output.home()
        });
        let steps: DiGraphMap<Named<'doc>, &str> = within.collect();
        let circles = tarjan_scc(&steps).into_iter().filter(|circle| circle.len() > 1);
        circles.map(|circle| Circled(circle.into_iter().collect())).collect()
    }
}

impl fmt::Display for Circled<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "steps of one feature lead back to each other: {}", Spelled(&self.0))
    }
}
