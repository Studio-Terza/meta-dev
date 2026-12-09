use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::sync::Arc;

use file_ports::Location;
use newtype::Wrapping;

use pipeline::{Edges, Measure};

use crate::claims::{Claim, Claims, Item, Kind, Line, Relation, Step};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Graph, Lint, Reads};
use crate::model::{Function, Held, Impl, Macro, Name, Reach, Receiver, Type};
use crate::resolved::{Id, Resolved};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Param {
    owner: String,
    name: String,
    path: Arc<Location>,
    line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Called {
    ty: String,
    name: String,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct BoundFacts {
        takes: Edges<Param, String>,
        colours: Edges<Called, Option<String>>,
    }
}

#[derive(Debug)]
struct Within {
    node: Option<String>,
    colour: Option<String>,
}

#[derive(Debug)]
pub(crate) struct TraitBoundParams<'file> {
    source: &'file Source,
    impls: Vec<Within>,
    facts: BoundFacts,
}

impl TraitBoundParams<'_> {
    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";

    fn named(written: Type<'_>) -> Option<String> {
        written.bare().path().and_then(|path| path.names().next_back()).map(Name::text)
    }
}

impl Hooks for TraitBoundParams<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let colour = item.implemented().and_then(|path| path.names().next_back()).map(Name::text);
        let node = TraitBoundParams::named(item.ty());
        self.impls.joining(vec![Within { node, colour }]);
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.impls.pop();
    }

    fn function(&mut self, method: Function<'_>) -> Descent {
        let signature = method.signature();
        let within = self.impls.last().filter(|_| method.held() == Held::Member);
        let borne = Some(signature.receiver()).filter(|taken| *taken != Receiver::Detached);
        let called = borne.and(within.and_then(|open| open.node.clone())).map(|ty| {
            let colour = within.and_then(|open| open.colour.clone());
            Edges::edge(Called { ty, name: signature.name().text() }, colour)
        });
        let shown = within
            .filter(|open| open.colour.is_none())
            .filter(|_inherent| method.visibility().reach() == Reach::Exported);
        let owner = shown.and_then(|open| open.node.clone());
        let params = owner.iter().flat_map(|_held| signature.parameters());
        let takes = params.filter_map(|parameter| {
            let name = parameter.binding()?;
            let taken = TraitBoundParams::named(parameter.ty())?;
            let place = Arc::clone(self.source.shown());
            let param = Param { owner: owner.clone()?, name: name.text(), path: place, line: name.line() };
            Some(Edges::edge(param, taken))
        });
        let found = BoundFacts { takes: Edges::total(takes), colours: called.unwrap_or_default() };
        self.facts = mem::take(&mut self.facts).joined(found);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Path
    }
}

impl<'file> Lint<'file> for TraitBoundParams<'file> {
    const HEADLINE: &'static str = "an edge that needs only a trait takes a generic: a parameter whose type offers only one trait's methods is bounded by that trait";

    type Fact = Findings;

    fn new(source: &'file Source) -> TraitBoundParams<'file> {
        TraitBoundParams { source, impls: Vec::new(), facts: BoundFacts::default() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }
}

impl<'file> Graph<'file> for TraitBoundParams<'file> {
    const READS: Reads = Reads::Declarations;

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let taking = self.facts.takes.nodes().flat_map(|param| {
            let taken = self.facts.takes.targets(param).into_iter().flatten();
            taken.map(|named| {
                let ty = Item::of(Kind::Type, &krate, std::slice::from_ref(named));
                Claim::new(param.item(&krate), Relation::Holds, ty, param.line)
            })
        });
        let coloured = self.facts.colours.nodes().flat_map(|called| {
            let traits = self.facts.colours.targets(called).into_iter().flatten();
            traits.map(|colour| {
                let ty = [Step::of(Kind::Type, &called.ty)];
                let shown = colour.iter().map(|named| Step::of(Kind::Trait, named));
                let named = [Step::of(Kind::Term, &called.name)];
                let method = Item::stepped(&krate, ty.into_iter().chain(shown).chain(named).collect());
                let owner = Item::of(Kind::Type, &krate, std::slice::from_ref(&called.ty));
                Claim::new(owner, Relation::Declares, method, 0)
            })
        });
        Claims::of(taking.chain(coloured))
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        TraitBoundParams::judging(resolved)
    }
}

impl Param {
    fn item(&self, krate: &str) -> Item {
        Item::stepped(krate, vec![Step::of(Kind::Type, &self.owner), Step::of(Kind::Local, &self.name)])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Bound<'claimed> {
    param: &'claimed Item,
    line: Line,
    file: Id,
}

#[derive(Debug)]
struct Judging<'claimed> {
    resolved: &'claimed Resolved<'claimed>,
    declared: BTreeSet<Id>,
    offers: BTreeMap<Id, BTreeSet<Option<&'claimed Step>>>,
}

impl TraitBoundParams<'_> {
    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let judging = Judging::of(resolved);
        let holds = resolved.stated(Relation::Holds);
        let taking = holds.filter(|row| resolved.item(row.subject).kind() == Kind::Local);
        let found = taking.filter_map(|row| {
            let bound = Bound { param: resolved.item(row.subject), line: row.line, file: row.file };
            judging.only(&bound, row.object)
        });
        found.collect()
    }
}

impl<'claimed> Judging<'claimed> {
    fn of(resolved: &'claimed Resolved) -> Judging<'claimed> {
        let stated: Vec<&crate::resolved::Row> = resolved.stated(Relation::Declares).collect();
        let owned = stated.iter().filter(|row| resolved.item(row.subject).kinded(Kind::File).is_some());
        let declared = owned.filter_map(|row| resolved.item(row.object).kinded(Kind::Type).map(|_ty| row.object));
        let offering = stated.iter().filter(|row| resolved.item(row.subject).kinded(Kind::Type).is_some());
        let held = offering.filter_map(|row| {
            let object = resolved.item(row.object);
            object.kinded(Kind::Term)?;
            let colour = object.steps().iter().find_map(|step| step.kinded(Kind::Trait));
            Some(BTreeMap::from([(row.subject, BTreeSet::from([colour]))]))
        });
        Judging { resolved, declared: declared.collect(), offers: Measure::total(held) }
    }

    fn colour(&self, taken: Id) -> Option<&'claimed Step> {
        let offered = self.offers.get(&self.declared.get(&taken).copied()?)?;
        let sole = match offered.len() {
            1 => offered.iter().next(),
            _ => None,
        }?;
        *sole
    }

    fn only(&self, param: &Bound<'_>, taken: Id) -> Option<Finding> {
        let colour = self.colour(taken)?;
        let named = self.resolved.item(taken);
        let problem =
            format_args!("{}: {} offers only {}'s methods", param.param.shown(), named.shown(), colour.shown());
        let found = Found::at(*param.line.inner(), problem, TraitBoundParams::FIX);
        Some(found.in_file(TraitBoundParams::HEADLINE, &self.resolved.filing(param.file).path))
    }
}
