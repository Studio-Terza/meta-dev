use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim, Claims, Grain, Item, Kind, Mark, Relation, Step};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint};
use crate::model::{
    Alias, Enum, Field, Function, Header, Held, Impl, Leaf, Macro, Module, Signature, Spoken, Struct, Trait, Type,
};
use crate::named::Named;
use crate::resolved::{Id, Member, Resolved, Shaped};
use crate::source::{Opened, Source};
use crate::workspace::Package;

#[derive(Clone, Debug)]
struct Naming {
    item: Item,
    anchor: Anchor,
    marks: Vec<Step>,
    applied: Option<Mark>,
}

#[derive(Clone, Debug)]
struct Scoped {
    owner: Item,
    parameters: Vec<Named>,
}

#[derive(Debug)]
struct Declaring {
    scoped: Scoped,
    stated: Vec<Claim>,
}

#[derive(Debug)]
struct Within {
    colour: Vec<Naming>,
    scoped: Scoped,
}

#[derive(Debug)]
pub(crate) struct OneEdge<'file> {
    source: &'file Source,
    opened: Opened<'file>,
    within: Option<Within>,
    claims: Gathered<Claim>,
}

impl OneEdge<'_> {
    const SELF: &'static str = "Self";
    const INHERENT: &'static str = "inherent";
    const FIX: &'static str = "keep one method per shape: merge them, or name what differs in a type or a trait";

    fn owning(&self, ty: Type<'_>) -> Option<Item> {
        let leaves = ty.bare().leaves();
        let (head, arguments) = leaves.split_first()?;
        let node = self.opened.reached(Kind::Type, &self.opened.spelling(head.path.rooting(), &head.path.spelled())?);
        let given = arguments.iter().filter_map(|leaf| leaf.path.spelled().pop());
        Some(node.stepping(given.map(|named| Step::of(Kind::Type, &named)).collect::<Vec<Step>>()))
    }

    fn naming(&self, kind: Kind, scoped: &Scoped, leaf: &Leaf<'_>) -> Option<Naming> {
        let spelled = leaf.path.spelled();
        let (first, rest) = spelled.split_first()?;
        let marks: Vec<Step> = leaf.borrows.iter().map(|borrowed| Step::Marked(borrowed.mark())).collect();
        let applied = leaf.path.applied().map(|_argument| Mark::Applied);
        let own = Some(first.read()).filter(|written| *written == OneEdge::SELF);
        let grown = scoped.parameters.iter().position(|parameter| parameter == first);
        let bound = own.map(|_own| scoped.owner.clone()).or_else(|| grown.map(Item::parameter));
        let within = bound.map(|held| {
            let deeper = rest.iter().map(|named| Step::of(kind, named));
            Naming { item: held.stepping(deeper), anchor: Anchor::Known, marks: marks.clone(), applied }
        });
        let reached = || {
            let path = self.opened.spelling(leaf.path.rooting(), &spelled)?;
            let item = self.source.item(kind, &path.names);
            Some(Naming { item, anchor: Anchor::Written(path.writing), marks, applied })
        };
        within.map_or_else(reached, Some)
    }

    fn written(&self, scoped: &Scoped, leaves: &[Leaf<'_>]) -> Vec<Naming> {
        let kinds = leaves.iter().map(|leaf| match leaf.spoken {
            Spoken::Trait => (Kind::Trait, leaf),
            Spoken::Type => (Kind::Type, leaf),
        });
        kinds.filter_map(|(kind, leaf)| self.naming(kind, scoped, leaf)).collect()
    }

    fn taking(held: &Item, leaves: &[Naming], line: Line) -> Vec<Claim> {
        let spotted = leaves.iter().enumerate();
        spotted
            .flat_map(|(at, leaf)| {
                let spot = held.stepping([Step::spot(at)].into_iter().chain(leaf.marks.iter().cloned()));
                let grown = Claim::new(held.clone(), Relation::Declares, spot.clone(), line);
                let applied = leaf.applied.map(|mark| {
                    let filled = held.crated(Grain::Whole).marking(mark);
                    Claim::new(spot.clone(), Relation::Holds, filled, line)
                });
                let named = Claim::new(spot, Relation::Names(leaf.anchor), leaf.item.clone(), line);
                [grown, named].into_iter().chain(applied)
            })
            .collect()
    }

    fn apart(&self, scoped: &Scoped, leaves: &[Leaf<'_>], line: Line) -> Vec<Claim> {
        OneEdge::taking(&scoped.owner.marking(Mark::Bounded), &self.written(scoped, leaves), line)
    }

    fn declaring(&self, kind: Kind, header: Header<'_>) -> Declaring {
        let owner = self.opened.item(kind, &[header.name.text()]);
        let module = self.opened.item(Kind::Module, &[]);
        let declared = Claim::new(module, Relation::Declares, owner.clone(), header.name.line());
        let scoped = Scoped { owner, parameters: header.generics.names() };
        let bounds = self.apart(&scoped, &header.generics.leaves(), header.generics.line());
        Declaring { stated: [declared].into_iter().chain(bounds).collect(), scoped }
    }

    fn holding<'node>(&self, header: Header<'_>, fields: impl Iterator<Item = Field<'node>>) -> Vec<Claim> {
        let Declaring { scoped, stated } = &self.declaring(Kind::Type, header);
        let spotted = fields.enumerate();
        let held = spotted.flat_map(|(at, field)| {
            let held = scoped.owner.stepping([Step::spot(at), Step::Marked(Mark::Held)]);
            let grown = Claim::new(scoped.owner.clone(), Relation::Declares, held.clone(), field.line());
            let leaves = self.written(scoped, &field.ty().leaves());
            [grown].into_iter().chain(OneEdge::taking(&held, &leaves, field.line()))
        });
        stated.iter().cloned().chain(held).collect()
    }

    fn stating(&self, within: &Within, signature: Signature<'_>) -> Vec<Claim> {
        let owner = &within.scoped.owner;
        let generics = signature.generics();
        let parameters = within.scoped.parameters.iter().cloned().chain(generics.names()).collect();
        let scoped = &Scoped { owner: owner.clone(), parameters };
        let bounds = self.apart(scoped, &generics.leaves(), generics.line());
        let coloured = within.colour.iter().enumerate().map(|(at, leaf)| match at {
            0 => leaf.item.naming(|named| Step::of(Kind::Trait, named)),
            _argument => leaf.item.naming(|named| Step::of(Kind::Type, named)),
        });
        let name = signature.name();
        let method = owner.stepping(coloured.chain([Step::of(Kind::Term, &name.text())]));
        let declared = Claim::new(owner.clone(), Relation::Declares, method.clone(), name.line());
        let borne = self.source.item(Kind::Crate, &[]).marking(signature.receiver().mark());
        let holds = Claim::new(method.clone(), Relation::Holds, borne, name.line());
        let colour = within.colour.first().map(|_held| {
            let worn = method.marking(Mark::Coloured);
            let grown = Claim::new(method.clone(), Relation::Declares, worn.clone(), name.line());
            [grown].into_iter().chain(OneEdge::taking(&worn, &within.colour, name.line()))
        });
        let gives = method.marking(Mark::Returned);
        let returned = signature.output().map(|ty| {
            let grown = Claim::new(method.clone(), Relation::Declares, gives.clone(), name.line());
            let leaves = self.written(scoped, &ty.leaves());
            [grown].into_iter().chain(OneEdge::taking(&gives, &leaves, name.line()))
        });
        let taken = signature.parameters().enumerate().flat_map(|(at, parameter)| {
            let bound = parameter.binding().map(|named| Step::of(Kind::Local, &named.text()));
            let taken = method.stepping([Step::spot(at)].into_iter().chain(bound));
            let line = parameter.line();
            let leaves = self.written(scoped, &parameter.ty().leaves());
            let grown = Claim::new(method.clone(), Relation::Declares, taken.clone(), line);
            [grown].into_iter().chain(OneEdge::taking(&taken, &leaves, line))
        });
        let shown = colour.into_iter().flatten().chain(returned.into_iter().flatten());
        [declared, holds].into_iter().chain(shown).chain(taken).chain(bounds).collect()
    }
}

impl Hooks for OneEdge<'_> {
    const READS: Nodes = Nodes::of(&[
        Node::Module,
        Node::Trait,
        Node::Impl,
        Node::Function,
        Node::Struct,
        Node::Enum,
        Node::Alias,
        Node::Macro,
    ]);

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let Declaring { scoped, stated } = self.declaring(Kind::Trait, item.header());
        self.claims.gathering(stated);
        self.within = Some(Within { scoped, colour: Vec::new() });
        Descent::Into
    }

    fn left_item_trait(&mut self, _: Trait<'_>) {
        self.within = None;
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        self.claims.gathering(self.holding(item.header(), item.fields()));
        Descent::Into
    }

    fn enumeration(&mut self, item: Enum<'_>) -> Descent {
        self.claims.gathering(self.holding(item.header(), item.fields()));
        Descent::Into
    }

    fn alias(&mut self, item: Alias<'_>) -> Descent {
        let Declaring { scoped, stated } = self.declaring(Kind::Type, item.header());
        self.claims.gathering(stated);
        self.claims.gathering(self.apart(&scoped, &item.ty().leaves(), item.ty().line()));
        Descent::Into
    }

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.opened.entered(module);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.opened.left();
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let generics = item.generics();
        let scoping = self.owning(item.ty()).map(|owner| Scoped { owner, parameters: generics.names() });
        let within = scoping.map(|scoped| {
            let colour = self.written(&scoped, &item.colour());
            Within { colour, scoped }
        });
        let apart = within.as_ref().map_or_default(|open| {
            let associated = item.associated().flat_map(Type::leaves);
            let written: Vec<Leaf<'_>> = generics.leaves().into_iter().chain(associated).collect();
            let worn = open.scoped.owner.marking(Mark::Bounded);
            let coloured = OneEdge::taking(&worn, &open.colour, item.line());
            self.apart(&open.scoped, &written, item.line()).into_iter().chain(coloured).collect::<Vec<Claim>>()
        });
        self.claims.gathering(apart);
        self.within = within;
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.within = None;
    }

    fn function(&mut self, method: Function<'_>) -> Descent {
        let stated = match method.held() {
            Held::Free => {
                let scoped = Scoped { owner: self.opened.item(Kind::Module, &[]), parameters: Vec::new() };
                self.stating(&Within { scoped, colour: Vec::new() }, method.signature())
            }
            Held::Member | Held::Declared => {
                self.within.as_ref().map_or_default(|open| self.stating(open, method.signature()))
            }
        };
        self.claims.gathering(stated);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for OneEdge<'file> {
    const HEADLINE: &'static str = "one edge between two nodes: a type has at most one method of each shape";

    fn new(source: &'file Source) -> OneEdge<'file> {
        OneEdge { source, opened: source.opened(), within: None, claims: Gathered::default() }
    }
}

impl<'file> Graph<'file> for OneEdge<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        let grouped = graph.owners().flat_map(|owned| {
            let members = owned.members.iter();
            members.map(move |member| BTreeMap::from([((owned.owner, graph.shaped(member.method)), vec![*member])]))
        });
        let shaped: BTreeMap<(Id, Shaped<Id>), Vec<Member>> = Measure::total(grouped);
        let crowded = shaped.into_iter().filter(|(_shape, members)| members.len() > 1);
        let doubled = crowded.filter(|(_shape, members)| {
            let worn = members.iter().filter_map(|member| graph.colour(member.method));
            let colours: BTreeSet<Vec<Id>> = worn.collect();
            colours.len() < members.len()
        });
        doubled.filter_map(|((owner, _shape), members)| OneEdge::finding(graph, owner, members)).collect()
    }
}

impl OneEdge<'_> {
    fn finding(graph: &Resolved, owner: Id, members: Vec<Member>) -> Option<Finding> {
        let mut ordered = members;
        ordered.sort_by_key(|member| {
            (graph.worn(member.method), graph.item(member.method), &graph.filing(member.file).path, member.line)
        });
        let named: Vec<String> = ordered
            .iter()
            .map(|member| {
                let worn = graph.worn(member.method).map_or(OneEdge::INHERENT, Item::shown);
                let method = graph.item(member.method).shown();
                format!("{worn} {method} at {}:{}", graph.filing(member.file).path.display(), member.line)
            })
            .collect();
        ordered.first().map(|first| {
            let node = graph.item(owner);
            let held = node.steps().iter().find_map(|step| step.kinded(Kind::Type)).map_or(node.shown(), Step::shown);
            let problem = format_args!("{held} has {} edges of one shape: {}", named.len(), named.join(", "));
            first.line.found(problem, OneEdge::FIX).in_file(OneEdge::HEADLINE, &graph.filing(first.file).path)
        })
    }
}
