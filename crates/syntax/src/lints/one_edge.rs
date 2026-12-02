use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Location;

use pipeline::{Edges, Measure};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::model::{Function, Held, Impl, Macro, Receiver, Stream};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Shape {
    root: Arc<Location>,
    node: String,
    receiver: Receiver,
    written: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Method {
    colour: Option<String>,
    name: String,
    path: Arc<Location>,
    line: usize,
}

#[derive(Debug)]
struct Within {
    node: Stream,
    shown: String,
    colour: Option<String>,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct EdgeFacts(Edges<Shape, Method>);
}

#[derive(Debug)]
pub(crate) struct OneEdge<'file> {
    source: &'file Source,
    impls: Vec<Within>,
    edges: EdgeFacts,
}

#[derive::hooked]
impl Hooks for OneEdge<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let colour = item.implemented().map(crate::model::Path::written);
        let node = item.ty().bare().tokens();
        self.impls.push(Within { shown: node.to_string(), node, colour });
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.impls.pop();
    }

    fn function(&mut self, method: Function<'_>) -> Descent {
        let signature = method.signature();
        let member = self.impls.last().filter(|_| method.held() == Held::Member);
        let edge = member.map(|within| {
            let shape = Shape {
                root: Arc::clone(self.source.module().crate_root()),
                node: within.shown.clone(),
                receiver: signature.receiver(),
                written: signature.shape().replaced(OneEdge::SELF, &within.node).to_string(),
            };
            let name = signature.name();
            let place = Method {
                colour: within.colour.clone(),
                name: name.text(),
                path: Arc::clone(self.source.shown()),
                line: name.line(),
            };
            EdgeFacts(Edges::edge(shape, place))
        });
        self.edges = std::mem::take(&mut self.edges).joined(edge.unwrap_or_default());
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Path
    }
}

impl<'file> Lint<'file> for OneEdge<'file> {
    const HEADLINE: &'static str = "one edge between two nodes: a type has at most one method of each shape";
    const READS: Reads = Reads::All;

    type Fact = EdgeFacts;

    fn new(source: &'file Source) -> OneEdge<'file> {
        OneEdge { source, impls: Vec::new(), edges: EdgeFacts::default() }
    }

    fn fact(self, _: &'file Source) -> EdgeFacts {
        self.edges
    }
}

impl Fact for EdgeFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let crowded = self.0.crowded();
        crowded
            .nodes()
            .filter_map(|shape| crowded.targets(shape).map(|methods| (shape, methods)))
            .filter(|(_, methods)| {
                methods.iter().filter_map(|method| method.colour.as_ref()).collect::<BTreeSet<_>>().len()
                    < methods.len()
            })
            .filter_map(|(shape, methods)| {
                let named: Vec<String> = methods
                    .iter()
                    .map(|method| {
                        let colour = method.colour.as_deref().unwrap_or("inherent");
                        format!("{colour} {} at {}:{}", method.name, method.path.display(), method.line)
                    })
                    .collect();
                methods.first().map(|first| {
                    let problem =
                        format_args!("{} has {} edges of one shape: {}", shape.node, methods.len(), named.join(", "));
                    Found::at(first.line, problem, OneEdge::FIX).in_file(OneEdge::HEADLINE, &first.path)
                })
            })
            .collect()
    }
}

impl OneEdge<'_> {
    const SELF: &'static str = "Self";
    const FIX: &'static str = "keep one method per shape: merge them, or name what differs in a type or a trait";
}
