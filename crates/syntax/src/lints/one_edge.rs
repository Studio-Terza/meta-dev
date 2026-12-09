use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;
use newtype::Wrapping;

use pipeline::{Edges, Measure};

use crate::claims::{Claim, Claims, Item, Kind, Relation, Step};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Graph, Lint, Reads};
use crate::model::{Function, Held, Impl, Macro, Receiver, Stream};
use crate::resolved::{Id, Resolved};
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

#[derive(Debug, Default)]
pub(crate) struct EdgeFacts(Edges<Shape, Method>);

#[derive(Debug)]
pub(crate) struct OneEdge<'file> {
    source: &'file Source,
    impls: Vec<Within>,
    edges: EdgeFacts,
}

impl Hooks for OneEdge<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let colour = item.implemented().map(crate::model::Path::written);
        let node = item.ty().bare().tokens();
        self.impls.joining(vec![Within { shown: node.text(), node, colour }]);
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
                written: signature.shape().replaced(OneEdge::SELF, &within.node).text(),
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
        self.edges = EdgeFacts(std::mem::take(&mut self.edges).0.joined(edge.unwrap_or_default().0));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Path
    }
}

impl<'file> Lint<'file> for OneEdge<'file> {
    const HEADLINE: &'static str = "one edge between two nodes: a type has at most one method of each shape";

    type Fact = Findings;

    fn new(source: &'file Source) -> OneEdge<'file> {
        OneEdge { source, impls: Vec::new(), edges: EdgeFacts::default() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }
}

impl<'file> Graph<'file> for OneEdge<'file> {
    const READS: Reads = Reads::Declarations;

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let held = self.edges.0.nodes().flat_map(|shape| {
            let methods = self.edges.0.targets(shape).into_iter().flatten();
            methods
                .map(|method| Claim::new(method.item(&krate, shape), Relation::Holds, shape.item(&krate), method.line))
        });
        Claims::of(held)
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        OneEdge::judging(resolved)
    }
}

impl Shape {
    fn item(&self, krate: &str) -> Item {
        let steps = [
            Step::of(Kind::Module, &self.root.display().to_string()),
            Step::of(Kind::Type, &self.node),
            Step::of(Kind::Shape, self.receiver.spelled()),
            Step::of(Kind::Shape, &self.written),
        ];
        Item::stepped(krate, steps.to_vec())
    }
}

impl Method {
    fn item(&self, krate: &str, shape: &Shape) -> Item {
        let root = [Step::of(Kind::Module, &shape.root.display().to_string()), Step::of(Kind::Type, &shape.node)];
        let colour = self.colour.iter().map(|colour| Step::of(Kind::Trait, colour));
        let named = [Step::of(Kind::Term, &self.name)];
        Item::stepped(krate, root.into_iter().chain(colour).chain(named).collect())
    }
}

#[derive(Clone, Debug)]
struct Edged {
    method: Id,
    path: Arc<Location>,
    line: usize,
}

impl OneEdge<'_> {
    const INHERENT: &'static str = "inherent";

    fn coloured(method: &Item) -> Option<&Step> {
        method.steps().iter().find_map(|step| step.kinded(Kind::Trait))
    }

    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let holds = resolved.stated(Relation::Holds);
        let shaping = holds.filter(|row| resolved.item(row.object).kinded(Kind::Shape).is_some()).map(|row| {
            let path = Arc::clone(&resolved.filing(row.file).path);
            BTreeMap::from([(row.object, vec![Edged { method: row.subject, path, line: *row.line.inner() }])])
        });
        let gathered: BTreeMap<Id, Vec<Edged>> = Measure::total(shaping);
        let shaped: BTreeMap<Id, Vec<Edged>> = gathered
            .into_iter()
            .map(|(shape, methods)| {
                let mut ordered = methods;
                ordered.sort_by_key(|edged| {
                    let method = resolved.item(edged.method);
                    let colour = OneEdge::coloured(method).map(Step::shown).map(str::to_owned);
                    (colour, method.shown().to_owned(), Arc::clone(&edged.path), edged.line)
                });
                (shape, ordered)
            })
            .collect();
        shaped
            .iter()
            .filter(|(_shape, methods)| methods.len() > 1)
            .filter(|(_shape, methods)| {
                let coloured = methods.iter().filter_map(|edged| OneEdge::coloured(resolved.item(edged.method)));
                let colours: BTreeSet<&str> = coloured.map(Step::shown).collect();
                colours.len() < methods.len()
            })
            .filter_map(|(shape, methods)| {
                let named: Vec<String> = methods
                    .iter()
                    .map(|edged| {
                        let method = resolved.item(edged.method);
                        let colour = OneEdge::coloured(method).map_or(OneEdge::INHERENT, Step::shown);
                        format!("{colour} {} at {}:{}", method.shown(), edged.path.display(), edged.line)
                    })
                    .collect();
                methods.first().map(|first| {
                    let held = resolved.item(*shape);
                    let node = held.steps().iter().find_map(|step| step.kinded(Kind::Type));
                    let shown = node.map_or_else(|| held.shown(), Step::shown);
                    let problem =
                        format_args!("{shown} has {} edges of one shape: {}", methods.len(), named.join(", "));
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
