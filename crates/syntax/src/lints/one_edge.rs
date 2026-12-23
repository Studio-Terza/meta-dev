use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;
use pipeline::{Gathered, Measure};

use crate::claims::{Anchor, Claim, Claims, Item, Kind, Mark, Relation, Step};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Graph, Lint};
use crate::model::{
    Alias, Constructor, Enum, Field, Function, Header, Held, Impl, Leaf, Macro, Module, Path, Signature, Spoken,
    Struct, Trait, Type,
};
use crate::named::Named;
use crate::resolved::{Id, Member, Resolved, Shaped};
use crate::rule::Rule;
use crate::source::{Opened, Source};
use crate::standard::Standard;
use crate::workspace::Package;

#[derive(Clone, Debug)]
struct Naming {
    item: Item,
    anchor: Anchor,
    address: Vec<Step>,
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

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Doubled<'graph> {
    #[strum(
        to_string = "{held} has {count} edges of one shape: {sites}",
        message = "keep one method per shape: merge them, or name what differs in a type or a trait"
    )]
    Edges { held: &'graph str, count: usize, sites: String },
}

#[derive(strum::Display, Clone, Copy, Debug)]
enum Site<'graph> {
    #[strum(to_string = "inherent {method} at {path}:{line}")]
    Inherent { method: &'graph str, path: &'graph Location, line: Line },
    #[strum(to_string = "{worn} {method} at {path}:{line}")]
    Worn { worn: &'graph str, method: &'graph str, path: &'graph Location, line: Line },
}

impl OneEdge<'_> {
    const SELF: &'static str = "Self";

    fn owning(&self, ty: Type<'_>) -> Option<Item> {
        let leaves = ty.bare().leaves();
        let (head, arguments) = leaves.split_first()?;
        let node = match head.made {
            Constructor::Named(path) => {
                self.opened.reached(Kind::Type, &self.opened.spelling(path.rooting(), &path.spelled())?)
            }
            Constructor::Builtin(built) => Standard::from(built).item(Kind::Type),
        };
        let given = arguments.iter().filter_map(|leaf| match leaf.made {
            Constructor::Named(path) => path.spelled().pop(),
            Constructor::Builtin(built) => Some(Standard::from(built).item(Kind::Type).naming(Named::clone)),
        });
        Some(node.stepping(given.map(|named| Step::of(Kind::Type, &named)).collect::<Vec<Step>>()))
    }

    fn naming(&self, scoped: &Scoped, leaf: &Leaf<'_>) -> Option<Naming> {
        let kind = match leaf.spoken {
            Spoken::Trait => Kind::Trait,
            Spoken::Type => Kind::Type,
        };
        let marks = leaf.borrows.iter().map(|borrowed| Step::Marked(borrowed.mark()));
        let address: Vec<Step> = leaf.at.iter().copied().map(Step::Spot).chain(marks).collect();
        match leaf.made {
            Constructor::Named(path) => self.reaching(kind, scoped, path, address),
            Constructor::Builtin(built) => {
                Some(Naming { item: Standard::from(built).item(Kind::Type), anchor: Anchor::Known, address })
            }
        }
    }

    fn reaching(&self, kind: Kind, scoped: &Scoped, path: Path<'_>, address: Vec<Step>) -> Option<Naming> {
        let spelled = path.spelled();
        let (first, rest) = spelled.split_first()?;
        let own = Some(first.read()).filter(|written| *written == OneEdge::SELF);
        let grown = scoped.parameters.iter().position(|parameter| parameter == first);
        let bound = own.map(|_own| scoped.owner.clone()).or_else(|| grown.map(Item::parameter));
        let within = bound.map(|held| {
            let deeper = rest.iter().map(|named| Step::of(kind, named));
            Naming { item: held.stepping(deeper), anchor: Anchor::Known, address: address.clone() }
        });
        let reached = || {
            let written = self.opened.spelling(path.rooting(), &spelled)?;
            let item = self.source.item(kind, &written.names);
            Some(Naming { item, anchor: Anchor::Written(written.writing), address })
        };
        within.map_or_else(reached, Some)
    }

    fn written(&self, scoped: &Scoped, leaves: &[Leaf<'_>]) -> Vec<Naming> {
        leaves.iter().filter_map(|leaf| self.naming(scoped, leaf)).collect()
    }

    fn taking(held: &Item, leaves: &[Naming], line: Line) -> Vec<Claim> {
        let spotted = leaves.iter().flat_map(|leaf| {
            let spot = held.stepping(leaf.address.iter().cloned());
            let grown = Claim::new(held.clone(), Relation::Declares, spot.clone(), line);
            [grown, Claim::new(spot, Relation::Names(leaf.anchor), leaf.item.clone(), line)]
        });
        spotted.collect()
    }

    fn slotted(above: &Item, held: &Item, leaves: &[Naming], line: Line) -> Vec<Claim> {
        let grown = Claim::new(above.clone(), Relation::Declares, held.clone(), line);
        [grown].into_iter().chain(OneEdge::taking(held, leaves, line)).collect()
    }

    fn apart(&self, scoped: &Scoped, leaves: &[Leaf<'_>], line: Line) -> Vec<Claim> {
        let bounded = scoped.owner.marking(Mark::Bounded);
        OneEdge::slotted(&scoped.owner, &bounded, &self.written(scoped, leaves), line)
    }

    fn declaring(&self, kind: Kind, header: Header<'_>) -> Declaring {
        let owner = self.opened.item(kind, &[header.name.text()]);
        let module = self.opened.item(Kind::Module, &[]);
        let declared = Claim::new(module, Relation::Declares, owner.clone(), header.name.line());
        let scoped = Scoped { owner, parameters: header.generics.names() };
        let bounds = self.apart(&scoped, &header.generics.leaves(), header.name.line());
        Declaring { stated: [declared].into_iter().chain(bounds).collect(), scoped }
    }

    fn holding<'node>(&self, header: Header<'_>, fields: impl Iterator<Item = Field<'node>>) -> Vec<Claim> {
        let Declaring { scoped, stated } = &self.declaring(Kind::Type, header);
        let spotted = fields.enumerate();
        let held = spotted.flat_map(|(at, field)| {
            let held = scoped.owner.stepping([Step::Spot(at), Step::Marked(Mark::Held)]);
            let leaves = self.written(scoped, &field.ty().leaves());
            OneEdge::slotted(&scoped.owner, &held, &leaves, field.line())
        });
        stated.iter().cloned().chain(held).collect()
    }

    fn stating(&self, within: &Within, signature: Signature<'_>) -> Vec<Claim> {
        let owner = &within.scoped.owner;
        let generics = signature.generics();
        let parameters = within.scoped.parameters.iter().cloned().chain(generics.names()).collect();
        let scoped = &Scoped { owner: owner.clone(), parameters };
        let coloured = within.colour.iter().enumerate().map(|(at, leaf)| match at {
            0 => leaf.item.naming(|named| Step::of(Kind::Trait, named)),
            _argument => leaf.item.naming(|named| Step::of(Kind::Type, named)),
        });
        let name = signature.name();
        let method = owner.stepping(coloured.chain([Step::of(Kind::Term, &name.text())]));
        let declared = Claim::new(owner.clone(), Relation::Declares, method.clone(), name.line());
        let borne = self.source.item(Kind::Crate, &[]).marking(signature.receiver().mark());
        let holds = Claim::new(method.clone(), Relation::Holds, borne, name.line());
        let slotted = |held: &Item, leaves: &[Naming], line: Line| OneEdge::slotted(&method, held, leaves, line);
        let colour =
            within.colour.first().map(|_held| slotted(&method.marking(Mark::Coloured), &within.colour, name.line()));
        let returned = signature.output().map(|ty| {
            let leaves = self.written(scoped, &ty.leaves());
            slotted(&method.marking(Mark::Returned), &leaves, name.line())
        });
        let written = generics.leaves();
        let bounds = written
            .first()
            .map(|_bound| slotted(&method.marking(Mark::Bounded), &self.written(scoped, &written), name.line()));
        let taken = signature.parameters().enumerate().flat_map(|(at, parameter)| {
            let bound = parameter.binding().map(|named| Step::of(Kind::Local, &named.text()));
            let taken = method.stepping([Step::Spot(at)].into_iter().chain(bound));
            slotted(&taken, &self.written(scoped, &parameter.ty().leaves()), parameter.line())
        });
        let apart = [colour, returned, bounds].into_iter().flatten().flatten();
        [declared, holds].into_iter().chain(apart).chain(taken).collect()
    }
}

impl Hooks for OneEdge<'_> {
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
        let held = scoped.owner.marking(Mark::Held);
        let named = self.written(&scoped, &item.ty().leaves());
        self.claims.gathering(stated);
        self.claims.gathering(OneEdge::slotted(&scoped.owner, &held, &named, item.ty().line()));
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
            let owner = &open.scoped.owner;
            let associated = item.associated().enumerate().flat_map(|(at, ty)| {
                let held = owner.stepping([Step::Spot(at), Step::Marked(Mark::Bounded)]);
                OneEdge::slotted(owner, &held, &self.written(&open.scoped, &ty.leaves()), ty.line())
            });
            let coloured = OneEdge::slotted(owner, &owner.marking(Mark::Coloured), &open.colour, item.line());
            let bounds = self.apart(&open.scoped, &generics.leaves(), item.line());
            bounds.into_iter().chain(coloured).chain(associated).collect::<Vec<Claim>>()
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
        let sites = ordered.iter().map(|member| {
            let method = graph.item(member.method).shown();
            let path = &graph.filing(member.file).path;
            match graph.worn(member.method) {
                Some(worn) => Site::Worn { worn: worn.shown(), method, path, line: member.line },
                None => Site::Inherent { method, path, line: member.line },
            }
        });
        let named: Vec<String> = sites.map(|site| site.to_string()).collect();
        ordered.first().map(|first| {
            let node = graph.item(owner);
            let typed = node.steps().iter().find(|step| step.kinded(|kind| kind == Kind::Type));
            let held = typed.map_or(node.shown(), Step::shown);
            let doubled = Doubled::Edges { held, count: named.len(), sites: named.join(", ") };
            first.line.found(&doubled).in_file(Rule::OneEdge, &graph.filing(first.file).path)
        })
    }
}
