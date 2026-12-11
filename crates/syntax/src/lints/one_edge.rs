use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{Gathered, Measure};

use crate::afforded::{Afforded, Member, Shaped};
use crate::claims::{Anchor, Claim, Claims, Item, Kind, Mark, Relation, Step, Writing, Written};
use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint};
use crate::model::{Enum, Field, Function, Held, Impl, Leaf, Macro, Module, Name, Reach, Signature, Struct, Type};
use crate::resolved::Id;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug)]
struct Naming {
    item: Item,
    anchor: Anchor,
    marks: Vec<Step>,
}

#[derive(Debug)]
struct Within {
    owner: Option<Item>,
    colour: Vec<Naming>,
}

#[derive(Debug)]
pub(crate) struct OneEdge<'file> {
    source: &'file Source,
    open: Vec<Vec<String>>,
    within: Option<Within>,
    claims: Gathered<Claim>,
}

impl OneEdge<'_> {
    const SELF: &'static str = "Self";
    const INHERENT: &'static str = "inherent";
    const FIX: &'static str = "keep one method per shape: merge them, or name what differs in a type or a trait";

    fn krate(&self) -> String {
        self.source.package().crate_name()
    }

    fn current(&self) -> Vec<String> {
        self.open.last().cloned().unwrap_or_default()
    }

    fn owning(&self, ty: Type<'_>) -> Option<Item> {
        let leaves = ty.bare().leaves();
        let (head, arguments) = leaves.split_first()?;
        let written = Written::spelling(head.path().rooting(), &head.path().spelled(), &self.current())?;
        let within: Vec<String> = match written.writing {
            Writing::Rooted => written.names,
            Writing::Below | Writing::Global => self.current().into_iter().chain(written.names).collect(),
        };
        let node = Item::rooted(Kind::Type, &self.krate(), self.source.module().crate_root(), &within);
        let given = arguments.iter().filter_map(|leaf| leaf.path().spelled().pop());
        Some(node.stepping(given.map(|named| Step::of(Kind::Type, &named)).collect::<Vec<Step>>()))
    }

    fn naming(&self, kind: Kind, owner: &Item, leaf: &Leaf<'_>) -> Option<Naming> {
        let spelled = leaf.path().spelled();
        let (first, rest) = spelled.split_first()?;
        let marks: Vec<Step> = leaf.borrows().iter().map(|borrowed| Step::Marked(borrowed.mark())).collect();
        let own = Some(first.as_str()).filter(|written| *written == OneEdge::SELF);
        let within = own.map(|_own| {
            let deeper = rest.iter().map(|named| Step::of(kind, named));
            Naming { item: owner.stepping(deeper), anchor: Anchor::Known, marks: marks.clone() }
        });
        let reached = || {
            let path = Written::spelling(leaf.path().rooting(), &spelled, &self.current())?;
            let item = path.item(kind, &self.krate());
            Some(Naming { item, anchor: Anchor::Written(path.writing), marks })
        };
        within.map_or_else(reached, Some)
    }

    fn written(&self, head: Kind, owner: &Item, leaves: &[Leaf<'_>]) -> Vec<Naming> {
        let kinds = leaves.iter().enumerate().map(|(at, leaf)| match at {
            0 => (head, leaf),
            _argument => (Kind::Type, leaf),
        });
        kinds.filter_map(|(kind, leaf)| self.naming(kind, owner, leaf)).collect()
    }

    fn taking(held: &Item, leaves: &[Naming], line: usize) -> Vec<Claim> {
        let spotted = leaves.iter().enumerate();
        spotted
            .flat_map(|(at, leaf)| {
                let spot = held.stepping([Step::spot(at)].into_iter().chain(leaf.marks.iter().cloned()));
                let grown = Claim::new(held.clone(), Relation::Declares, spot.clone(), line);
                [grown, Claim::new(spot, Relation::Names(leaf.anchor), leaf.item.clone(), line)]
            })
            .collect()
    }

    fn declaring(&self, name: Name<'_>) -> Item {
        let within: Vec<String> = self.current().into_iter().chain([name.text()]).collect();
        Item::rooted(Kind::Type, &self.krate(), self.source.module().crate_root(), &within)
    }

    fn holding<'node>(&self, owner: &Item, fields: impl Iterator<Item = Field<'node>>) -> Vec<Claim> {
        let spotted = fields.enumerate();
        spotted
            .flat_map(|(at, field)| {
                let held = owner.stepping([Step::spot(at), Step::Marked(Mark::Held)]);
                let grown = Claim::new(owner.clone(), Relation::Declares, held.clone(), field.line());
                let leaves = self.written(Kind::Type, owner, &field.ty().leaves());
                [grown].into_iter().chain(OneEdge::taking(&held, &leaves, field.line()))
            })
            .collect()
    }

    fn stating(&self, within: &Within, signature: Signature<'_>) -> Vec<Claim> {
        let owner = within.owner.clone().unwrap_or_else(|| Item::stepped(&self.krate(), Vec::new()));
        let coloured = within.colour.iter().enumerate().map(|(at, leaf)| match at {
            0 => Step::of(Kind::Trait, leaf.item.shown()),
            _argument => Step::of(Kind::Type, leaf.item.shown()),
        });
        let name = signature.name();
        let method = owner.stepping(coloured.chain([Step::of(Kind::Term, &name.text())]));
        let declared = Claim::new(owner.clone(), Relation::Declares, method.clone(), name.line());
        let borne = Item::marked(&self.krate(), signature.receiver().mark());
        let holds = Claim::new(method.clone(), Relation::Holds, borne, name.line());
        let colour = within.colour.first().map(|_held| {
            let worn = method.marking(Mark::Coloured);
            let grown = Claim::new(method.clone(), Relation::Declares, worn.clone(), name.line());
            [grown].into_iter().chain(OneEdge::taking(&worn, &within.colour, name.line()))
        });
        let gives = method.marking(Mark::Returned);
        let returned = signature.output().map(|ty| {
            let grown = Claim::new(method.clone(), Relation::Declares, gives.clone(), name.line());
            let leaves = self.written(Kind::Type, &owner, &ty.leaves());
            [grown].into_iter().chain(OneEdge::taking(&gives, &leaves, name.line()))
        });
        let taken = signature.parameters().enumerate().flat_map(|(at, parameter)| {
            let bound = parameter.binding().map(|named| Step::of(Kind::Local, &named.text()));
            let taken = method.stepping([Step::spot(at)].into_iter().chain(bound));
            let line = parameter.line();
            let leaves = self.written(Kind::Type, &owner, &parameter.ty().leaves());
            let grown = Claim::new(method.clone(), Relation::Declares, taken.clone(), line);
            [grown].into_iter().chain(OneEdge::taking(&taken, &leaves, line))
        });
        let shown = colour.into_iter().flatten().chain(returned.into_iter().flatten());
        [declared, holds].into_iter().chain(shown).chain(taken).collect()
    }
}

impl Hooks for OneEdge<'_> {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Impl, Node::Function, Node::Struct, Node::Enum, Node::Macro]);

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let owner = self.declaring(item.name());
        let held = self.holding(&owner, item.fields());
        self.claims.gathering(held);
        Descent::Into
    }

    fn enumeration(&mut self, item: Enum<'_>) -> Descent {
        let owner = self.declaring(item.name());
        let held = self.holding(&owner, item.fields());
        self.claims.gathering(held);
        Descent::Into
    }

    fn module(&mut self, module: Module<'_>) -> Descent {
        let inline = module
            .items()
            .map(|_items| self.current().into_iter().chain([module.name().text()]).collect::<Vec<String>>());
        self.open.joining(vec![inline.unwrap_or_else(|| self.current())]);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.open.pop();
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let owner = self.owning(item.ty());
        let worn = owner.as_ref().zip(item.implemented());
        let colour = worn.map_or_default(|(held, written)| self.written(Kind::Trait, held, &written.leaves()));
        self.within = Some(Within { owner, colour });
        Descent::Into
    }

    fn function(&mut self, method: Function<'_>) -> Descent {
        let member = self.within.as_ref().filter(|_| method.held() == Held::Member);
        let within = member.filter(|open| open.owner.is_some());
        let shown = within.filter(|open| !open.colour.is_empty() || method.visibility().reach() == Reach::Exported);
        let stated = shown.map_or_default(|open| self.stating(open, method.signature()));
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
        let open = vec![source.module().names().to_vec()];
        OneEdge { source, open, within: None, claims: Gathered::default() }
    }
}

impl<'file> Graph<'file> for OneEdge<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        OneEdge::judging(afforded)
    }
}

impl OneEdge<'_> {
    fn judging(afforded: &Afforded<'_>) -> Vec<Finding> {
        let grouped = afforded.owners().flat_map(|owned| {
            let members = owned.members.iter();
            members.map(move |member| {
                BTreeMap::from([((owned.owner, afforded.shaped(member.method)), vec![member.clone()])])
            })
        });
        let shaped: BTreeMap<(Id, Shaped<Id>), Vec<Member>> = Measure::total(grouped);
        let crowded = shaped.into_iter().filter(|(_shape, members)| members.len() > 1);
        let doubled = crowded.filter(|(_shape, members)| {
            let worn = members.iter().filter_map(|member| afforded.colour(member.method));
            let colours: BTreeSet<Vec<Id>> = worn.collect();
            colours.len() < members.len()
        });
        doubled.filter_map(|((owner, _shape), members)| OneEdge::finding(afforded, owner, members)).collect()
    }

    fn finding(afforded: &Afforded<'_>, owner: Id, members: Vec<Member>) -> Option<Finding> {
        let resolved = afforded.resolved();
        let mut ordered = members;
        ordered.sort_by_key(|member| {
            (afforded.shown(member.method), resolved.item(member.method), Arc::clone(&member.path), member.line)
        });
        let named: Vec<String> = ordered
            .iter()
            .map(|member| {
                let shown = afforded.shown(member.method).map_or(OneEdge::INHERENT, Item::shown);
                let method = resolved.item(member.method).shown();
                format!("{shown} {method} at {}:{}", member.path.display(), member.line)
            })
            .collect();
        ordered.first().map(|first| {
            let node = resolved.item(owner);
            let held = node.steps().iter().find_map(|step| step.kinded(Kind::Type)).map_or(node.shown(), Step::shown);
            let problem = format_args!("{held} has {} edges of one shape: {}", named.len(), named.join(", "));
            Found::at(first.line, problem, OneEdge::FIX).in_file(OneEdge::HEADLINE, &first.path)
        })
    }
}
