use std::collections::BTreeSet;
use std::iter;
use std::sync::Arc;

use pipeline::Gathered;

use crate::claims::{Claim, Claims, Item, Kind, Mark, Relation};
use crate::finding::{Finding, Findings, Found, Line};
use crate::hooks::{Descent, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint, Telling};
use crate::model::{Enum, Function, Held, Impl, Name, Segment, Signature, Struct, Type, TypePath};
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct BareOutcomes<'file> {
    source: &'file Source,
    found: Gathered<Found>,
    claims: Gathered<Claim>,
    signed: Option<Signed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Signed {
    Ours,
    Theirs,
}

#[derive(Debug)]
enum Shape<'signature> {
    Flag,
    Unit,
    Optional(Name<'signature>),
    Valued,
}

#[derive(Debug)]
struct Read<'signature> {
    unit: Option<Type<'signature>>,
    named: Option<Name<'signature>>,
    nested: Option<Segment<'signature>>,
}

impl<'signature> Shape<'signature> {
    const FLAG: &'static str = "bool";
    const RESULT: &'static str = "Result";
    const OPTION: &'static str = "Option";
    const ERROR: &'static str = "Error";
    fn of(output: Option<Type<'signature>>) -> Shape<'signature> {
        output.and_then(Type::last).map_or(Shape::Valued, Shape::shaped)
    }

    fn shaped(outer: Segment<'signature>) -> Shape<'signature> {
        let peeled = iter::successors(Some(outer), |segment| Shape::read(*segment).nested);
        let last = peeled.last().unwrap_or(outer);
        let Read { unit, named, nested } = Shape::read(last);
        match (last.name(), unit, named, nested) {
            (ident, _, _, _) if ident == Shape::FLAG => Shape::Flag,
            (ident, Some(_), _, _) if ident == Shape::RESULT => Shape::Unit,
            (ident, None, Some(failure), None) if ident == Shape::OPTION => Shape::Optional(failure),
            _ => Shape::Valued,
        }
    }

    fn read(last: Segment<'signature>) -> Read<'signature> {
        let first = last.types().next();
        let unit = first.filter(|argument| argument.tuple().is_some_and(|tuple| tuple.width() == 0));
        let named = first.and_then(Type::last).map(Segment::name);
        let wrapping = Some(last.name()).filter(|ident| *ident == Shape::RESULT || *ident == Shape::OPTION);
        let nested = wrapping
            .and(first)
            .and_then(Type::last)
            .filter(|inner| [Shape::FLAG, Shape::RESULT, Shape::OPTION].iter().any(|outcome| inner.name() == outcome));
        Read { unit, named, nested }
    }
}

impl BareOutcomes<'_> {
    pub(crate) const HEADLINE: &'static str = "a function returns what it found or made, never a bare outcome: no bool, no Result<(), E>, no Option<()>, no Option of a failure";
    pub(crate) const WITNESS: &'static str =
        "carry the thing that was found: the matched node, the value that passed, or an enum naming the case";
    const FIX: &'static str = "return what the check established or a receipt of what the effect did: an enum to match on, a Result carrying the value, or a proof type";

    fn shaped(&mut self, signature: Signature<'_>) {
        let name = signature.name();
        let bare = |shown: &str| name.line().found(format_args!("fn {} -> {shown}", name.text()), BareOutcomes::FIX);
        match Shape::of(signature.output()) {
            Shape::Flag => self.found.gathering(vec![bare("bool")]),
            Shape::Unit => self.found.gathering(vec![bare("Result<(), _>")]),
            Shape::Optional(failure) => {
                let function = self.source.item(Kind::Term, &[name.text()]);
                let returned = self.source.item(Kind::Type, &[failure.text()]);
                self.claims.gathering(vec![Claim::new(function, Relation::Returns, returned, name.line())]);
            }
            Shape::Valued => {}
        }
    }

    fn failure(&self, ident: Name<'_>) -> Claim {
        let mark = self.source.item(Kind::Crate, &[]).marking(Mark::Failure);
        Claim::new(self.source.item(Kind::Type, &[ident.text()]), Relation::Holds, mark, Line::default())
    }

    fn declared(&mut self, ident: Name<'_>) -> Descent {
        let named = self.source.item(Kind::Type, &[ident.text()]);
        self.claims.gathering(vec![self.source.states(Relation::Declares, named, Line::default())]);
        Descent::Into
    }
}

impl Hooks for BareOutcomes<'_> {
    const READS: Nodes = Nodes::of(&[Node::Impl, Node::Function, Node::TypePath, Node::Struct, Node::Enum]);

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let implemented = item.implemented().and_then(|path| path.names().next_back());
        let failure = implemented
            .filter(|last| *last == Shape::ERROR)
            .and_then(|_| item.ty().last())
            .map(|failure| self.failure(failure.name()));
        self.claims.gathering(Vec::from_iter(failure));
        self.signed = Some(implemented.map_or(Signed::Ours, |_| Signed::Theirs));
        Descent::Into
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let enclosing = self.signed.filter(|_| function.held() == Held::Member);
        let ours = (enclosing.unwrap_or(Signed::Ours) == Signed::Ours).then_some(function.signature());
        ours.map_or_default(|signature| self.shaped(signature));
        Descent::Into
    }

    fn type_path(&mut self, written: TypePath<'_>) -> Descent {
        let last = written.path().last();
        let arguments = || last.into_iter().flat_map(Segment::types);
        let failure = last
            .filter(|segment| segment.name() == Shape::RESULT)
            .and(arguments().nth(1))
            .and_then(Type::last)
            .map(|failure| self.failure(failure.name()));
        let unit = arguments().next().and_then(Type::tuple).filter(|tuple| tuple.width() == 0);
        let option = last.filter(|segment| segment.name() == Shape::OPTION).and(unit).and(last);
        let presence =
            option.map(|segment| segment.name().line().found("Option<()>, a bool in disguise", BareOutcomes::WITNESS));
        self.found.gathering(Vec::from_iter(presence));
        self.claims.gathering(Vec::from_iter(failure));
        Descent::Into
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        self.declared(item.name())
    }

    fn enumeration(&mut self, item: Enum<'_>) -> Descent {
        self.declared(item.name())
    }
}

impl<'file> Lint<'file> for BareOutcomes<'file> {
    const HEADLINE: &'static str = BareOutcomes::HEADLINE;

    fn new(source: &'file Source) -> BareOutcomes<'file> {
        BareOutcomes { source, found: Gathered::default(), claims: Gathered::default(), signed: None }
    }
}

impl<'file> Telling<'file> for BareOutcomes<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.flagged(BareOutcomes::HEADLINE, self.found)
    }
}

impl<'file> Graph<'file> for BareOutcomes<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        BareOutcomes::judging(graph)
    }
}

impl BareOutcomes<'_> {
    fn marked(resolved: &Resolved, mark: Mark) -> BTreeSet<&Item> {
        let holds = resolved.stated(Relation::Holds);
        let held =
            holds.filter(|row| resolved.item(row.object).holds(mark).is_some()).map(|row| resolved.item(row.subject));
        held.collect()
    }

    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let failures = BareOutcomes::marked(resolved, Mark::Failure);
        let stated = resolved.stated(Relation::Declares);
        let declared: BTreeSet<&Item> = stated.filter_map(|row| resolved.item(row.object).kinded(Kind::Type)).collect();
        let anywhere: BTreeSet<&str> = failures.iter().map(|named| named.shown()).collect();
        let returns = resolved.stated(Relation::Returns);
        let found = returns
            .filter(|row| {
                let returned = resolved.item(row.object);
                let own = Some(returned).filter(|named| declared.contains(*named));
                own.map_or_else(|| anywhere.contains(returned.shown()), |named| failures.contains(named))
            })
            .map(|row| {
                let (named, returned) = (resolved.item(row.subject), resolved.item(row.object));
                let said = format_args!("fn {} -> Option<{}>", named.shown(), returned.shown());
                let found = row.line.found(said, BareOutcomes::FIX);
                found.in_file(BareOutcomes::HEADLINE, &resolved.filing(row.file).path)
            });
        found.collect()
    }
}
